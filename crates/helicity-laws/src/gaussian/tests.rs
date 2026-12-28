//! The gates B3.11a and B3.11b were held to: Boys against its own quadrature, `S`/`T`/`V` against closed
//! forms, the angular elements against a spherical quadrature about the nucleus, and `(ab|cd)` against the `s`–`s`
//! potential integrated on a Cartesian grid.
//!
//! Nothing here needs the standard library: the crate is `no_std`, the tests compare floats and panic through
//! `core`, and the kernel policy's `no_std` rule cannot tell a separate test file from kernel code — so this file
//! imports no `std` rather than asking the rule to trust a filename.

use super::product::product;
use super::series::{Series, MAX_TERMS};
use super::*;
use crate::spheroid::gauss_legendre;
use helicity_dmath::{cos, exp, fabs, fmax, fmin, ipow, pow, sin, sin_cos, sqrt, PI};

/// `Π (r − R)^{n}`, the polynomial factor of a primitive.
#[allow(clippy::needless_range_loop)] // the index is the Cartesian axis
fn polynomial(p: &Primitive, r: [f64; 3]) -> f64 {
    let mut value = 1.0;
    for axis in 0..3 {
        value *= ipow(r[axis] - p.centre[axis], p.powers()[axis]);
    }
    value
}

/// The value and the gradient of a primitive at `r`, written out from the definition and the product rule,
/// with nothing borrowed from the integrator under test.
#[allow(clippy::needless_range_loop)] // the index is the Cartesian axis
fn value_and_gradient(p: &Primitive, r: [f64; 3]) -> (f64, [f64; 3]) {
    let mut r2 = 0.0;
    for axis in 0..3 {
        let d = r[axis] - p.centre[axis];
        r2 += d * d;
    }
    let exponential = exp(-p.alpha * r2);
    let poly = polynomial(p, r);
    let mut gradient = [0.0; 3];
    for axis in 0..3 {
        let d = r[axis] - p.centre[axis];
        let n = p.powers()[axis];
        let mut derivative = if n == 0 {
            0.0
        } else {
            n as f64 * ipow(d, n - 1)
        };
        for other in 0..3 {
            if other != axis {
                derivative *= ipow(r[other] - p.centre[other], p.powers()[other]);
            }
        }
        // the product rule on the polynomial, then the exponential's own −2α(r − R)
        gradient[axis] = p.norm() * exponential * (derivative - 2.0 * p.alpha * d * poly);
    }
    (p.norm() * exponential * poly, gradient)
}

/// The potential of an `s`–`s` product at a point: `(2π/ρ) K N_c N_d F₀(ρ|r−Q|²)`. This is B3.11a's gated
/// closed form, so as an oracle for the two-electron integral it shares no code with the Hermite route — and
/// it is *smooth* everywhere, which is why a Cartesian grid can integrate it where it could not integrate the
/// nuclear `1/r`.
fn s_potential(c: &Primitive, d: &Primitive, r: [f64; 3]) -> f64 {
    let (q, rho, k) = product(c, d);
    let mut separation = 0.0;
    for axis in 0..3 {
        let delta = r[axis] - q[axis];
        separation += delta * delta;
    }
    k * c.norm() * d.norm() * (2.0 * PI / rho) * boys(0, rho * separation)
}

/// `(ab|cd)` with `c` and `d` both `s`, by integrating the `ab` density against that potential over a
/// Cartesian grid. The `r₁₂` singularity has been integrated away analytically, which is the only reason this
/// is cheap enough to be a test.
fn potential_oracle(a: &Primitive, b: &Primitive, c: &Primitive, d: &Primitive) -> f64 {
    let (x, w) = cube();
    let mut total = 0.0;
    for (xi, wi) in x.iter().zip(w.iter()) {
        for (yj, wj) in x.iter().zip(w.iter()) {
            for (zk, wk) in x.iter().zip(w.iter()) {
                let r = [*xi, *yj, *zk];
                let (va, _) = value_and_gradient(a, r);
                let (vb, _) = value_and_gradient(b, r);
                total += wi * wj * wk * va * vb * s_potential(c, d, r);
            }
        }
    }
    total
}

/// The `s`–`s` two-electron integral in closed form, `2π^{5/2}/(γρ√(γ+ρ)) K_ab K_cd N⁴ F₀(T)`.
fn ssss_closed(a: &Primitive, b: &Primitive, c: &Primitive, d: &Primitive) -> f64 {
    let (p, gamma, k1) = product(a, b);
    let (q, rho, k2) = product(c, d);
    let mut separation = 0.0;
    for axis in 0..3 {
        let delta = p[axis] - q[axis];
        separation += delta * delta;
    }
    let t = gamma * rho / (gamma + rho) * separation;
    2.0 * PI * PI * sqrt(PI) / (gamma * rho * sqrt(gamma + rho))
        * k1
        * k2
        * boys(0, t)
        * a.norm()
        * b.norm()
        * c.norm()
        * d.norm()
}

/// Integration nodes on `[−5, 5]` per axis. The product Gaussian of every pair used here is below 1e−26 at the
/// boundary, and 64 nodes per axis converge the smooth integrands past 1e−14.
fn cube() -> ([f64; 64], [f64; 64]) {
    let mut x = [0.0; 64];
    let mut w = [0.0; 64];
    gauss_legendre(64, -5.0, 5.0, &mut x, &mut w);
    (x, w)
}

/// `∫ f dV` about `c`, in C-centred spherical coordinates. Writing `1/|r − c| dV = r dr dμ dφ` is the whole
/// point: the nuclear integrand has a cusp at the nucleus, and a Cartesian grid cannot see it — it was 1.5e−2
/// out when this gate was first written, which is exactly why the gate exists.
fn spherical_integral(c: [f64; 3], f: impl Fn([f64; 3]) -> f64) -> f64 {
    let mut r = [0.0; 64];
    let mut wr = [0.0; 64];
    let mut mu = [0.0; 48];
    let mut wmu = [0.0; 48];
    let mut phi = [0.0; 48];
    let mut wphi = [0.0; 48];
    gauss_legendre(64, 0.0, 12.0, &mut r, &mut wr);
    gauss_legendre(48, -1.0, 1.0, &mut mu, &mut wmu);
    gauss_legendre(48, 0.0, 2.0 * PI, &mut phi, &mut wphi);
    let mut total = 0.0;
    for (radius, wr) in r.iter().zip(wr.iter()) {
        for (cosine, wmu) in mu.iter().zip(wmu.iter()) {
            let sine = sqrt(fmax(1.0 - cosine * cosine, 0.0));
            for (angle, wphi) in phi.iter().zip(wphi.iter()) {
                let point = [
                    c[0] + radius * sine * cos(*angle),
                    c[1] + radius * sine * sin(*angle),
                    c[2] + radius * cosine,
                ];
                total += wr * wmu * wphi * radius * f(point);
            }
        }
    }
    total
}

/// The Boys function against its own definition, `∫₀¹ u^{2m} e^{−tu²} du`. The substitution `u = v/√t` before
/// the quadrature is not cosmetic: without it a fixed grid cannot see a bump of width `1/√t`, and at `t = 10⁴`
/// the reference itself was wrong by 1e−2. With it, the tail beyond `v = 8` is `e^{−64}`.
#[test]
fn boys_is_the_integral_that_defines_it() {
    let mut x = [0.0; 48];
    let mut w = [0.0; 48];
    let mut worst = 0.0f64;
    let mut at = (0u32, 0.0f64);
    for m in 0..=6u32 {
        for t in [
            1e-9, 1e-6, 1e-3, 0.01, 0.3, 1.0, 3.0, 5.0, 5.999, 6.0, 7.0, 9.0, 12.0, 25.0, 50.0,
            100.0, 300.0, 1e3, 1e4,
        ] {
            let limit = fmin(sqrt(t), 8.0);
            gauss_legendre(48, 0.0, limit, &mut x, &mut w);
            let mut reference = 0.0;
            for (node, weight) in x.iter().zip(w.iter()) {
                reference += weight * ipow(*node, 2 * m) * exp(-node * node);
            }
            reference /= pow(t, (2 * m + 1) as f64 / 2.0);
            let deviation = fabs(boys(m, t) - reference) / reference;
            if deviation > worst {
                worst = deviation;
                at = (m, t);
            }
        }
    }
    assert!(
        worst < 5e-13,
        "Boys worst relative deviation {} at m = {}, t = {}",
        worst,
        at.0,
        at.1
    );
    assert!(fabs(boys(0, 0.0) - 1.0) < 1e-15);
    assert!(fabs(boys(3, 0.0) - 1.0 / 7.0) < 1e-15);
    // The large-t remainder is *exponential*, not algebraic: F₀(t) − ½√(π/t) ~ e^{−t}/(2t√t), which at
    // t = 10⁴ is far below the last bit, so the branch that returns ½√(π/t) there is exact rather than
    // merely close. This is the one place the gate can say "correct", and it says it.
    assert!(fabs(boys(0, 1e4) - 0.5 * sqrt(PI / 1e4)) < 1e-18);
}

/// Normalised primitives have unit self-overlap at any angular momentum, and `s`–`p` on one centre is zero by
/// parity — exactly zero, which is what catches a coefficient that mixes the two directions.
#[test]
fn the_diagonal_overlaps_are_one() {
    for &alpha in &[0.11, 0.5, 1.0, 2.7, 9.0] {
        let s = Primitive::s([0.3, -0.2, 0.7], alpha);
        assert!(
            fabs(overlap(&s, &s) - 1.0) < 1e-13,
            "⟨s|s⟩ at α = {}",
            alpha
        );
        for axis in 0..3u8 {
            let p = Primitive::p([0.3, -0.2, 0.7], alpha, axis);
            assert!(
                fabs(overlap(&p, &p) - 1.0) < 1e-13,
                "⟨p|p⟩ on axis {} at α = {}",
                axis,
                alpha
            );
            assert!(
                fabs(overlap(&s, &p)) < 1e-16,
                "s–p overlap {} is not zero",
                overlap(&s, &p)
            );
        }
    }
}

/// The two-centre `s`–`s` overlap against `(π/γ)^{3/2} K N_a N_b`, the textbook expression, which reaches the
/// Hermite machinery only through the normalisation — an independent check of the product theorem.
/// `R = 1.4`, `α = 0.5`, `β = 0.75` gives `0.538689201007762`.
#[test]
fn the_two_centre_s_overlap_is_the_closed_form() {
    for &(separation, alpha, beta) in &[(1.4, 0.5, 0.75), (2.0, 1.2, 0.4), (0.7, 2.0, 2.0)] {
        let a = Primitive::s([0.0, 0.0, 0.0], alpha);
        let b = Primitive::s([separation, 0.0, 0.0], beta);
        let gamma = alpha + beta;
        let exact = pow(PI / gamma, 1.5)
            * exp(-alpha * beta / gamma * separation * separation)
            * a.norm()
            * b.norm();
        assert!(
            fabs(overlap(&a, &b) - exact) / exact < 1e-13,
            "overlap {} vs {}",
            overlap(&a, &b),
            exact
        );
    }
    let a = Primitive::s([0.0, 0.0, 0.0], 0.5);
    let b = Primitive::s([1.4, 0.0, 0.0], 0.75);
    assert!(
        fabs(overlap(&a, &b) - 0.538_689_201_007_762) < 1e-15,
        "the pinned two-centre value {}",
        overlap(&a, &b)
    );
}

/// The kinetic energy's one-centre closed forms: `3α/2` for a normalised `s` and `5α/2` for a `p`, the `p`
/// value being larger by `α` because two of its three gradient terms cancel. The two-centre element has no
/// closed form at all, and is the quadrature gate's job below.
#[test]
fn the_kinetic_energy_has_its_closed_forms() {
    for &alpha in &[0.11, 0.5, 1.0, 2.7] {
        let s = Primitive::s([0.1, 0.2, -0.3], alpha);
        assert!(
            fabs(kinetic(&s, &s) - 1.5 * alpha) < 1e-13,
            "T_ss {} vs {}",
            kinetic(&s, &s),
            1.5 * alpha
        );
        let p = Primitive::p([0.1, 0.2, -0.3], alpha, 0);
        assert!(
            fabs(kinetic(&p, &p) - 2.5 * alpha) < 1e-12,
            "T_pp {} vs {}",
            kinetic(&p, &p),
            2.5 * alpha
        );
        assert!(fabs(kinetic(&s, &p)) < 1e-15, "s–p kinetic is not zero");
    }
}

/// The gradient overlap against its own definition: `⟨a|∂x|b⟩ = −∂⟨a|b⟩/∂B_x` by translation, so a
/// centred finite difference of [`overlap`] in `b`'s centre must reproduce it to the difference's own
/// accuracy. Antisymmetry (`⟨a|∂x|b⟩ = −⟨b|∂x|a⟩`, integration by parts with vanishing boundary) is
/// the second, independent route — a sign error in either term fails both.
#[test]
fn the_gradient_overlap_is_minus_the_centre_derivative_of_the_overlap() {
    let cases = [
        (
            Primitive::s([0.0, 0.0, 0.0], 0.8),
            Primitive::s([1.4, 0.3, -0.2], 0.75),
        ),
        (
            Primitive::p([0.2, -0.1, 0.4], 1.3, 0),
            Primitive::component([1.1, 0.5, 0.0], 0.6, 2, 3),
        ),
        (
            Primitive::p([-0.4, 0.3, 0.9], 0.45, 2),
            Primitive::s([0.7, -0.6, 0.1], 2.2),
        ),
    ];
    let h = 1e-5;
    for (a, b) in cases {
        for axis in 0..3 {
            let mut plus = b;
            let mut minus = b;
            match axis {
                0 => {
                    plus.centre[0] += h;
                    minus.centre[0] -= h;
                }
                1 => {
                    plus.centre[1] += h;
                    minus.centre[1] -= h;
                }
                _ => {
                    plus.centre[2] += h;
                    minus.centre[2] -= h;
                }
            }
            let finite_difference = (overlap(&a, &plus) - overlap(&a, &minus)) / (2.0 * h);
            let direct = gradient_overlap(&a, &b, axis);
            assert!(
                fabs(direct + finite_difference) < 1e-8,
                "axis {axis}: gradient {} vs minus the centre difference {}",
                direct,
                -finite_difference
            );
            assert!(
                fabs(direct + gradient_overlap(&b, &a, axis)) < 1e-12,
                "axis {axis}: antisymmetry broken: {} vs {}",
                direct,
                gradient_overlap(&b, &a, axis)
            );
        }
    }
}

/// A `1s` sitting on its nucleus: `−Z ∫e^{−2αr²}/r = −Z N² π/α`, exact in closed form. The displaced case is
/// checked against an `erf` series, which shares nothing with the continued fraction inside [`boys`].
#[test]
fn the_nuclear_attraction_is_the_two_closed_forms() {
    for &alpha in &[0.5, 0.7, 1.9] {
        let a = Primitive::s([0.0, 0.0, 0.0], alpha);
        let n2 = a.norm() * a.norm();
        let at_nucleus = nuclear(&a, &a, 1.0, [0.0, 0.0, 0.0]);
        assert!(
            fabs(at_nucleus + n2 * PI / alpha) < 1e-13,
            "V at the nucleus {} vs {}",
            at_nucleus,
            -n2 * PI / alpha
        );
        let r = 1.3;
        let gamma = 2.0 * alpha;
        let x = sqrt(gamma * r * r);
        let mut series = 0.0;
        let mut term = x;
        let mut k = 0u32;
        while k < 200 {
            let add = term / (2 * k + 1) as f64;
            series += add;
            if fabs(add) < 1e-19 * fabs(series) {
                break;
            }
            k += 1;
            term *= -x * x / k as f64;
        }
        // erf(x) = 2/√π Σ (−1)^k x^{2k+1}/(k!(2k+1)), and F₀(t) = ½√(π/t) erf(√t)
        let f0 = 0.5 * sqrt(PI / (gamma * r * r)) * 2.0 / sqrt(PI) * series;
        let exact = -n2 * (2.0 * PI / gamma) * f0;
        let numeric = nuclear(&a, &a, 1.0, [0.0, 0.0, r]);
        assert!(
            fabs(numeric - exact) / fabs(exact) < 1e-12,
            "displaced V {} vs {}",
            numeric,
            exact
        );
    }
}

/// A quadrature of all three one-electron integrals, on grids that know nothing about Hermite functions: the
/// statement that each closed form above is the integral it claims to be — including the two-centre kinetic
/// element and the two-centre nuclear attraction, which have no closed form at all.
///
/// The pinned values for `p_x` at the origin, `α = 0.9`, against `s` at `(0.2, −0.1, 0.6)`, `β = 0.5` are
/// `⟨a|b⟩ = 0.1114427272025688` and `⟨a|−½∇²|b⟩ = 0.16966302338576794`; the nuclear attraction of the same
/// pair of `s` functions with the nucleus at `(0.3, 0.2, −0.5)` is `−0.8489775051137138`.
#[test]
fn a_quadrature_agrees_with_every_closed_form() {
    let (x, w) = cube();
    let a = Primitive::p([0.0, 0.0, 0.0], 0.9, 0);
    let b = Primitive::s([0.2, -0.1, 0.6], 0.5);
    let (mut quad_overlap, mut quad_kinetic) = (0.0, 0.0);
    for (xi, wi) in x.iter().zip(w.iter()) {
        for (yj, wj) in x.iter().zip(w.iter()) {
            for (zk, wk) in x.iter().zip(w.iter()) {
                let r = [*xi, *yj, *zk];
                let weight = wi * wj * wk;
                let (va, ga) = value_and_gradient(&a, r);
                let (vb, gb) = value_and_gradient(&b, r);
                quad_overlap += weight * va * vb;
                quad_kinetic += weight * 0.5 * (ga[0] * gb[0] + ga[1] * gb[1] + ga[2] * gb[2]);
            }
        }
    }
    assert!(
        fabs(quad_overlap - overlap(&a, &b)) < 1e-12,
        "overlap quadrature {} vs {}",
        quad_overlap,
        overlap(&a, &b)
    );
    assert!(
        fabs(quad_kinetic - kinetic(&a, &b)) < 1e-12,
        "kinetic quadrature {} vs {}",
        quad_kinetic,
        kinetic(&a, &b)
    );
    // the nuclear attraction is s-only at this rung, so it gets its own bra and ket
    let sa = Primitive::s([0.0, 0.0, 0.0], 0.9);
    let sb = Primitive::s([0.2, -0.1, 0.6], 0.5);
    let c = [0.3, 0.2, -0.5];
    let density =
        |point: [f64; 3]| value_and_gradient(&sa, point).0 * value_and_gradient(&sb, point).0;
    let quad_nuclear = spherical_integral(c, density);
    assert!(
        fabs(quad_nuclear + nuclear(&sa, &sb, 1.0, c)) / quad_nuclear < 1e-11,
        "nuclear quadrature {} vs {}",
        -quad_nuclear,
        nuclear(&sa, &sb, 1.0, c)
    );
}

/// `⟨a|r|b⟩` against a Cartesian quadrature of `r g_a g_b`, for the four cases that separate the identity's two
/// terms: `s·s` (the `A_x` term only, since the raised power is zero for `s`), `p·s` and `s·p` off-centre (both
/// terms), `p·p` on different axes (a diagonal and an off-diagonal element), and `p·p` on the same axis at two
/// centres, which is the case where the normalisation ratio is not 1 and the centres are not the same.
#[test]
fn the_dipole_integral_agrees_with_a_cartesian_quadrature() {
    let (x, w) = cube();
    let cases: [(&Primitive, &Primitive); 5] = [
        (
            &Primitive::s([0.0, 0.0, 0.0], 0.9),
            &Primitive::s([0.2, -0.1, 0.6], 0.5),
        ),
        (
            &Primitive::p([0.0, 0.0, 0.0], 0.9, 0),
            &Primitive::s([0.2, -0.1, 0.6], 0.5),
        ),
        (
            &Primitive::s([0.0, 0.0, 0.0], 1.4),
            &Primitive::p([0.2, -0.1, 0.6], 0.5, 2),
        ),
        (
            &Primitive::p([0.0, 0.0, 0.0], 0.9, 0),
            &Primitive::p([0.2, -0.1, 0.6], 0.5, 1),
        ),
        (
            &Primitive::p([0.0, 0.0, 0.0], 0.9, 2),
            &Primitive::p([0.2, -0.1, 0.6], 0.5, 2),
        ),
    ];
    for (a, b) in cases {
        let mut quad = [0.0; 3];
        for (xi, wi) in x.iter().zip(w.iter()) {
            for (yj, wj) in x.iter().zip(w.iter()) {
                for (zk, wk) in x.iter().zip(w.iter()) {
                    let r = [*xi, *yj, *zk];
                    let weight =
                        wi * wj * wk * value_and_gradient(a, r).0 * value_and_gradient(b, r).0;
                    for axis in 0..3 {
                        quad[axis] += weight * r[axis];
                    }
                }
            }
        }
        let exact = dipole(a, b);
        for axis in 0..3 {
            assert!(
                fabs(quad[axis] - exact[axis]) < 1e-12,
                "component {axis}: quadrature {} vs {} (bra {:?}, ket {:?})",
                quad[axis],
                exact[axis],
                a,
                b
            );
        }
    }
}

/// Nothing in an integral may depend on where the molecule is. Every element is recomputed after a rigid
/// translation, and the overlap after a rotation, and all of them must return the same number: the test that
/// catches a centre coordinate used where a difference was meant, which is the mistake a Gaussian code makes
/// once.
#[test]
fn the_integrals_are_invariant_under_rotation_and_translation() {
    let a = Primitive::p([0.0, 0.0, 0.0], 0.9, 0);
    let b = Primitive::s([0.0, 0.0, 1.1], 0.5);
    let shift = [0.3, -0.2, 0.15];
    let a2 = Primitive::p([shift[0], shift[1], shift[2]], 0.9, 0);
    let b2 = Primitive::s([shift[0], shift[1], shift[2] + 1.1], 0.5);
    assert!(fabs(overlap(&a2, &b2) - overlap(&a, &b)) < 1e-14);
    assert!(fabs(kinetic(&a2, &b2) - kinetic(&a, &b)) < 1e-14);
    let s0 = Primitive::s([0.0, 0.0, 0.0], 0.9);
    let s2 = Primitive::s(shift, 0.9);
    let at_origin = nuclear(&s0, &s0, 1.0, [0.0, 0.0, 0.0]);
    assert!(
        fabs(nuclear(&s2, &s2, 1.0, shift) - at_origin) < 1e-14,
        "the nuclear attraction moved under translation"
    );

    // A rotation about z mixes `p_x` and `p_y` and leaves `p_z` alone. Rotating *both* the function and the
    // centre is the identity `⟨R f|R g⟩ = ⟨f|g⟩`, so `cos θ⟨p_x|s⟩ + sin θ⟨p_y|s⟩` over a rotated centre must
    // reproduce the unrotated element. The centre is off the axis on purpose: on the axis the second term
    // vanishes and the check would be vacuous.
    let (cosine, sine) = sin_cos(0.645_771_839);
    let rotate = |v: [f64; 3]| {
        [
            cosine * v[0] - sine * v[1],
            sine * v[0] + cosine * v[1],
            v[2],
        ]
    };
    let px = Primitive::p([0.0, 0.0, 0.0], 0.9, 0);
    let py = Primitive::p([0.0, 0.0, 0.0], 0.9, 1);
    let pz = Primitive::p([0.0, 0.0, 0.0], 0.9, 2);
    let centre = [0.4, 0.0, 1.1];
    let unrotated = Primitive::s(centre, 0.5);
    let rotated = Primitive::s(rotate(centre), 0.5);
    let combined = cosine * overlap(&px, &rotated) + sine * overlap(&py, &rotated);
    assert!(
        fabs(combined - overlap(&px, &unrotated)) < 1e-14,
        "rotation: {} vs {}",
        combined,
        overlap(&px, &unrotated)
    );
    // p_z is invariant under a rotation about z, so its element must not move either
    assert!(
        fabs(overlap(&pz, &rotated) - overlap(&pz, &unrotated)) < 1e-14,
        "p_z moved under a rotation about z"
    );
}

/// The angular nuclear attraction, against three things at once: the value two independent oracles agreed on
/// in B3.11a's prototype, the `s`-only closed form it must reduce to, and a spherical quadrature — about the
/// nucleus, where `1/|r−C| dV = r dr dμ dφ` and the cusp is gone.
///
/// The pinned number is the one the *old* prototype got wrong by 79 %: `(p_x^A|1/r_C|s_B)` came back as
/// −0.1948 from a Hermite formula whose `W_x` had been folded into the coefficient and kept as a power. The `s`
/// gates could not see it, because at `s` the term is zero. That is why the gate is angular.
#[test]
fn the_angular_nuclear_attraction_matches_its_oracles() {
    let a = Primitive::p([0.0, 0.0, 0.0], 0.9, 0);
    let b = Primitive::s([0.0, 0.0, 0.6], 0.5);
    let c = [0.2, 0.1, -0.3];
    assert!(
        fabs(nuclear(&a, &b, 1.0, c) + 0.109_088_781_785_3) < 1e-11,
        "(p_x|1/r|s) = {}",
        nuclear(&a, &b, 1.0, c)
    );
    // and at `s` it must be the closed form, which is the reduction that hid the bug last time
    let s1 = Primitive::s([0.1, -0.2, 0.3], 0.9);
    let s2 = Primitive::s([0.2, -0.1, 0.6], 0.5);
    let m = s1.norm() * s2.norm();
    let (p, gamma, k) = product(&s1, &s2);
    let mut d2 = 0.0;
    for axis in 0..3 {
        let delta = p[axis] - c[axis];
        d2 += delta * delta;
    }
    let s_closed = -m * k * (2.0 * PI / gamma) * boys(0, gamma * d2);
    assert!(fabs(nuclear(&s1, &s2, 1.0, c) - s_closed) / fabs(s_closed) < 1e-14);

    let cases = [
        (
            Primitive::p([0.1, -0.2, 0.3], 0.9, 0),
            Primitive::s([0.2, -0.1, 0.6], 0.5),
        ),
        (
            Primitive::s([0.1, -0.2, 0.3], 0.9),
            Primitive::p([0.2, -0.1, 0.6], 0.5, 0),
        ),
        (
            Primitive::p([0.1, -0.2, 0.3], 0.9, 2),
            Primitive::p([0.2, -0.1, 0.6], 0.5, 2),
        ),
        (
            Primitive::p([0.1, -0.2, 0.3], 0.9, 0),
            Primitive::p([0.2, -0.1, 0.6], 0.5, 1),
        ),
        (
            Primitive::p([0.1, -0.2, 0.3], 0.9, 1),
            Primitive::p([0.2, -0.1, 0.6], 0.5, 1),
        ),
    ];
    for (left, right) in cases {
        let density = |point: [f64; 3]| {
            value_and_gradient(&left, point).0 * value_and_gradient(&right, point).0
        };
        let quad = -spherical_integral(c, density);
        let exact = nuclear(&left, &right, 1.0, c);
        assert!(
            fabs(quad - exact) / fabs(quad) < 1e-11,
            "nuclear {} vs quadrature {}",
            exact,
            quad
        );
    }
}

/// The capacity of a differentiated [`Series`](super::series::Series), measured rather than argued.
///
/// An `f` on each of four centres asks for twelve differentiations in one axis, and `MAX_TERMS` has to hold twice
/// the widest list that *feeds* a differentiation. Before `d` existed the constant was `64` on the strength of a
/// comment whose own arithmetic was wrong, and the first `d`–`d` two-electron integral tripped the guard; the
/// `f` that def2-SVP's gold carries tripped it the same way at 256. So the number is *counted*: every
/// distribution of up to twelve orders across three axes, at the exponent a real integral uses.
#[test]
fn the_series_is_big_enough_for_every_f_it_can_be_asked() {
    let k = 0.7;
    let mut worst = 0;
    let mut at = [0u32; 3];
    // The guard's own quantity: the widest list that is ever *input* to a differentiation, since the output can
    // at most double it. (`differentiate` returns a new list while the old is borrowed, so two lists are live.)
    let mut worst_input = 0;
    for px in 0..=12u32 {
        for py in 0..=(12 - px) {
            for pz in 0..=(12 - px - py) {
                let mut series = Series::seed(1.0);
                for axis in 0..3 {
                    for _ in 0..[px, py, pz][axis] {
                        if series.terms() > worst_input {
                            worst_input = series.terms();
                        }
                        series = series.differentiate(axis, k);
                    }
                }
                if series.terms() > worst {
                    worst = series.terms();
                    at = [px, py, pz];
                }
            }
        }
    }
    // Measured, and *not* what the first derivation predicted (for `d`: 70 terms and at eight orders in one axis
    // rather than spread across three, against a guessed 48). At twelve orders the widest list is again one
    // axis: 924 terms live, fed by a 462-term list, so the guard wants `2 · 462 = 924 ≤ MAX_TERMS` — the
    // capacity the constant now holds.
    assert_eq!(worst, 924, "the widest series at orders {at:?}");
    assert!(
        2 * worst_input <= MAX_TERMS,
        "{} terms live at once, over a capacity of {MAX_TERMS}",
        2 * worst_input
    );
}

/// The six Cartesian `d` primitives on `centre`, through the one function that fixes their order.
fn d_set(centre: [f64; 3], alpha: f64) -> [Primitive; 6] {
    let mut out = [Primitive::s(centre, alpha); 6];
    for (component, slot) in out.iter_mut().enumerate() {
        *slot = Primitive::component(centre, alpha, 2, component);
    }
    out
}

/// The six Cartesian `d` functions, each against the grid that knows nothing about how they were built: the norm
/// constant, the monomial, and `components()`' count in one gate.
///
/// The diagonal is `1` by construction of [`Primitive::norm`], so on its own it would be a tautology; the
/// off-diagonal elements are not. `⟨xx|yy⟩` is **not** zero — the Cartesian quadratics are not an orthogonal set,
/// and the contamination `xx + yy + zz` is the reason a `d` shell in this crate is six functions rather than five.
#[test]
fn every_cartesian_d_component_is_normalised_against_the_cube() {
    let (x, w) = cube();
    let centre = [0.0, 0.0, 0.0];
    let set = d_set(centre, 0.9);
    assert_eq!(components(2), set.len(), "six Cartesian quadratics");
    let mut gram = [[0.0; 6]; 6];
    for (i, first) in set.iter().enumerate() {
        for (j, second) in set.iter().enumerate().skip(i) {
            let mut total = 0.0;
            for (a, wa) in x.iter().zip(w.iter()) {
                for (b, wb) in x.iter().zip(w.iter()) {
                    for (c, wc) in x.iter().zip(w.iter()) {
                        let r = [*a, *b, *c];
                        let value =
                            value_and_gradient(first, r).0 * value_and_gradient(second, r).0;
                        total += wa * wb * wc * value;
                    }
                }
            }
            gram[i][j] = total;
            gram[j][i] = total;
        }
    }
    for (i, row) in gram.iter().enumerate() {
        assert!(
            fabs(row[i] - 1.0) < 1e-12,
            "component {i} has self-overlap {}",
            row[i]
        );
        for (j, &value) in row.iter().enumerate().skip(i + 1) {
            assert!(
                fabs(value - overlap(&set[i], &set[j])) < 1e-12,
                "⟨{}|{}⟩ = {value} on the grid, {} in the integral",
                i,
                j,
                overlap(&set[i], &set[j])
            );
        }
    }
    // The one number that says the set is Cartesian and not pure: `⟨xx|yy⟩` shares the grid's opinion that it is
    // not zero. A pure five-function `d` would give zero here, and that is a different basis set.
    assert!(
        fabs(gram[0][1]) > 0.1,
        "⟨xx|yy⟩ = {} — a contamination-free set is not what this reader reads",
        gram[0][1]
    );
}

/// The kinetic energy of a `d` function, `T = ½∫∇g·∇h dV` over the cube.
///
/// The identity holds for any pair of real functions vanishing at infinity and shares nothing with the Hermite
/// route — the gradient comes from the definition, the product rule written out by hand. It is the gate that would
/// catch a `d` normalisation that is right on the diagonal and wrong under a derivative, which is exactly the way
/// `(2α)^{(i+j+k)/2}` goes wrong.
#[test]
fn the_kinetic_energy_of_a_d_function_is_half_the_gradient_inner_product() {
    let (x, w) = cube();
    let set = d_set([0.0, 0.0, 0.0], 0.9);
    let partners = [
        Primitive::s([0.0, 0.0, 0.6], 0.5),
        Primitive::p([0.2, 0.1, -0.3], 0.7, 1),
        Primitive::component([0.3, -0.2, 0.4], 1.1, 2, 3),
    ];
    for (component, d) in set.iter().enumerate() {
        for partner in &partners {
            let mut total = 0.0;
            for (a, wa) in x.iter().zip(w.iter()) {
                for (b, wb) in x.iter().zip(w.iter()) {
                    for (c, wc) in x.iter().zip(w.iter()) {
                        let r = [*a, *b, *c];
                        let (_, left) = value_and_gradient(d, r);
                        let (_, right) = value_and_gradient(partner, r);
                        let mut dot = 0.0;
                        for axis in 0..3 {
                            dot += left[axis] * right[axis];
                        }
                        total += wa * wb * wc * 0.5 * dot;
                    }
                }
            }
            let exact = kinetic(d, partner);
            // A zero is a legal answer here — parity can make an element vanish exactly — so the tolerance is
            // absolute against the integral's own scale rather than relative to an element that is zero.
            assert!(
                fabs(total - exact) < 1e-11 * fmax(1.0, fabs(total)),
                "T({component}) = {exact}, the gradient says {total}"
            );
        }
    }
}

/// The nuclear attraction of each `d` component, against a spherical quadrature about the nucleus — the same gate
/// the `p` functions have, extended to the quadratic polynomials.
///
/// It is the gate that matters most for `d`: the Hermite index now runs to `t = 2` on each axis, so a coefficient
/// folded into the power *and* kept as a power — B3.11a's own bug, which no `s` gate could see — becomes reachable
/// at three different `t` values at once.
#[test]
fn the_angular_nuclear_attraction_of_a_d_matches_its_quadrature() {
    let c = [0.2, 0.1, -0.3];
    let set = d_set([0.1, -0.2, 0.3], 0.9);
    let partners = [
        Primitive::s([0.2, -0.1, 0.6], 0.5),
        Primitive::p([0.2, -0.1, 0.6], 0.5, 1),
        Primitive::component([0.0, 0.4, -0.2], 0.8, 2, 4),
    ];
    for (component, d) in set.iter().enumerate() {
        for partner in &partners {
            let density = |point: [f64; 3]| {
                value_and_gradient(d, point).0 * value_and_gradient(partner, point).0
            };
            let quad = -spherical_integral(c, density);
            let exact = nuclear(d, partner, 1.0, c);
            assert!(
                fabs(quad - exact) < 1e-11 * fmax(1.0, fabs(quad)),
                "(d{component}|1/r|…) = {exact}, quadrature {quad}"
            );
        }
    }
}

/// `∂/∂C` of the nuclear attraction against a difference quotient of it, for `s`, `p` and mixed pairs.
///
/// The Hellmann–Feynman term in a nuclear gradient is exactly this derivative, and it is the one a gradient is most
/// often missing: `∂/∂A` moves the charge cloud and `∂/∂C` moves the point it is attracted to, and only the second
/// survives at a symmetric geometry. Gated here rather than only through an energy, so that a sign error shows up in
/// one line instead of inside a molecule.
#[test]
fn the_nuclear_centre_derivative_is_the_difference_quotient() {
    let pairs = [
        (
            Primitive::s([0.1, -0.2, 0.3], 0.9),
            Primitive::s([0.2, -0.1, 0.6], 0.5),
        ),
        (
            Primitive::p([0.1, -0.2, 0.3], 0.9, 0),
            Primitive::p([0.2, -0.1, 0.6], 0.5, 2),
        ),
        (
            Primitive::component([0.1, -0.2, 0.3], 0.9, 2, 3),
            Primitive::s([0.2, -0.1, 0.6], 0.5),
        ),
    ];
    let c = [0.2, 0.1, -0.3];
    for (a, b) in pairs {
        for axis in 0..3 {
            let h = 1e-6;
            let mut plus = c;
            plus[axis] += h;
            let mut minus = c;
            minus[axis] -= h;
            let quotient = (nuclear(&a, &b, 1.0, plus) - nuclear(&a, &b, 1.0, minus)) / (2.0 * h);
            let analytic = nuclear_centre_derivative(&a, &b, 1.0, c, axis);
            assert!(
                fabs(analytic - quotient) < 1e-6 * fmax(1.0, fabs(quotient)),
                "axis {axis}: {analytic} analytic, {quotient} by difference"
            );
        }
    }
}

/// The two-electron integral at `s`: the closed form `2π^{5/2}/(γρ√(γ+ρ)) K K N⁴ F₀(T)`, which pins the
/// constant, the reduced exponent and the normalisation in one number. `0.6125558832824876` is what four
/// primitives on four centres give.
#[test]
fn the_two_electron_integral_has_its_s_closed_form() {
    let pairs = [
        (
            Primitive::s([0.0, 0.0, 0.0], 0.9),
            Primitive::s([0.0, 0.0, 0.6], 0.5),
            Primitive::s([0.2, 0.1, -0.3], 0.7),
            Primitive::s([0.3, -0.2, 0.4], 1.1),
        ),
        (
            Primitive::s([0.1, 0.2, -0.1], 1.7),
            Primitive::s([0.0, 0.3, 0.2], 0.4),
            Primitive::s([-0.2, 0.1, 0.5], 1.2),
            Primitive::s([0.4, 0.0, -0.3], 0.8),
        ),
    ];
    for (a, b, c, d) in pairs {
        let exact = ssss_closed(&a, &b, &c, &d);
        let value = eri(&a, &b, &c, &d);
        assert!(
            fabs(value - exact) / exact < 1e-13,
            "(ss|ss) {} vs closed form {}",
            value,
            exact
        );
    }
    let (a, b, c, d) = pairs[0];
    assert!(
        fabs(eri(&a, &b, &c, &d) - 0.612_555_883_282_487_6) < 1e-13,
        "the pinned (ss|ss) {}",
        eri(&a, &b, &c, &d)
    );
}

/// Angular two-electron integrals, against the potential quadrature — on the bra side and on the ket side,
/// because the ket arrives with a sign (`∂/∂Q = −∂/∂P`) that the `s`–`s` gate cannot see. Includes a `d`
/// function, which drives the Hermite index to four.
#[test]
fn the_two_electron_integral_matches_the_potential_quadrature() {
    let s_a = Primitive::s([0.0, 0.0, 0.0], 0.9);
    let s_b = Primitive::s([0.0, 0.0, 0.6], 0.5);
    let s_c = Primitive::s([0.2, 0.1, -0.3], 0.7);
    let s_d = Primitive::s([0.3, -0.2, 0.4], 1.1);
    // bra angular: the ket stays `s`–`s`, so its potential is the closed form
    let bras = [
        Primitive::p([0.0, 0.0, 0.0], 0.9, 0),
        Primitive::p([0.0, 0.0, 0.0], 0.9, 2),
        Primitive {
            centre: [0.0, 0.0, 0.0],
            alpha: 0.9,
            i: 2,
            j: 0,
            k: 0,
        },
        // The rest of the `d` set, and not only the axial components: `xy` is the one that mixes two axes, which
        // is where a per-axis Hermite table has to be right about which axis it is differentiating.
        Primitive::component([0.0, 0.0, 0.0], 0.9, 2, 1),
        Primitive::component([0.0, 0.0, 0.0], 0.9, 2, 3),
        Primitive::component([0.0, 0.0, 0.0], 0.9, 2, 5),
    ];
    for bra in bras {
        let value = eri(&bra, &s_b, &s_c, &s_d);
        let quad = potential_oracle(&bra, &s_b, &s_c, &s_d);
        assert!(
            fabs(value - quad) / fabs(quad) < 1e-10,
            "bra angular {} vs quadrature {}",
            value,
            quad
        );
    }
    // ket angular: the roles swap, and this is the side the sign lives on
    let kets = [
        Primitive::p([0.2, 0.1, -0.3], 0.7, 0),
        Primitive::p([0.2, 0.1, -0.3], 0.7, 1),
    ];
    for ket in kets {
        let value = eri(&s_a, &s_b, &ket, &s_d);
        let quad = potential_oracle(&ket, &s_d, &s_a, &s_b);
        assert!(
            fabs(value - quad) / fabs(quad) < 1e-10,
            "ket angular {} vs quadrature {}",
            value,
            quad
        );
    }
    // Both sides angular at once has no potential oracle that does not use the same machinery, so it is
    // covered by permutation and Schwarz below and, at B3.11c, by an RHF energy against published limits.
    let both = eri(&s_a, &s_b, &Primitive::p([0.2, 0.1, -0.3], 0.7, 1), &s_d);
    assert!(both.is_finite() && both != 0.0);
}

/// The symmetries a two-electron integral has whether or not anyone is watching: eightfold permutation, the
/// Schwarz bound `|(ab|cd)| ≤ √(ab|ab)√(cd|cd)`, positivity of `(ab|ab)`, and invariance under a rigid shift of
/// all four centres.
#[test]
#[allow(clippy::needless_range_loop)] // four nested indices over the same slice are the four centres
fn the_two_electron_integral_is_symmetric_and_bounded() {
    let a = Primitive::p([0.0, 0.0, 0.0], 0.9, 0);
    let b = Primitive::s([0.0, 0.0, 0.6], 0.5);
    let c = Primitive::p([0.2, 0.1, -0.3], 0.7, 1);
    let d = Primitive::s([0.3, -0.2, 0.4], 1.1);
    let reference = eri(&a, &b, &c, &d);
    for other in [
        eri(&b, &a, &c, &d),
        eri(&a, &b, &d, &c),
        eri(&c, &d, &a, &b),
        eri(&b, &a, &d, &c),
    ] {
        assert!(
            fabs(other - reference) <= 1e-13 * fmax(fabs(reference), 1.0),
            "permutation: {} vs {}",
            other,
            reference
        );
    }
    // Schwarz, on six pairs
    let primitives = [
        a,
        b,
        c,
        d,
        Primitive::p([0.3, -0.2, 0.4], 1.1, 2),
        Primitive::s([0.1, 0.1, 0.1], 2.0),
    ];
    for i in 0..primitives.len() {
        for j in 0..primitives.len() {
            let left = eri(
                &primitives[i],
                &primitives[j],
                &primitives[i],
                &primitives[j],
            );
            assert!(left > 0.0, "(ab|ab) is not positive");
            for k in 0..primitives.len() {
                for l in 0..primitives.len() {
                    let value = eri(
                        &primitives[i],
                        &primitives[j],
                        &primitives[k],
                        &primitives[l],
                    );
                    let right = eri(
                        &primitives[k],
                        &primitives[l],
                        &primitives[k],
                        &primitives[l],
                    );
                    let bound = sqrt(left) * sqrt(right);
                    assert!(
                        fabs(value) <= bound * (1.0 + 1e-12),
                        "Schwarz: {} > {}",
                        fabs(value),
                        bound
                    );
                }
            }
        }
    }
    // translation of all four centres
    let shift = [0.25, -0.4, 0.15];
    let moved = |p: &Primitive| Primitive {
        centre: [
            p.centre[0] + shift[0],
            p.centre[1] + shift[1],
            p.centre[2] + shift[2],
        ],
        alpha: p.alpha,
        i: p.i,
        j: p.j,
        k: p.k,
    };
    assert!(
        fabs(eri(&moved(&a), &moved(&b), &moved(&c), &moved(&d)) - reference) < 1e-13,
        "the two-electron integral moved under translation"
    );
}
