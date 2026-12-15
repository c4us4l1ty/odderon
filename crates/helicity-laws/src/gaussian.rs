//! Cartesian Gaussians: the basis the many-centre solver is built on — B3.11a.
//!
//! Every two-centre integral in this crate so far came from Slater functions in prolate spheroidal coordinates,
//! and the reason is that hydrogen has an exact `exp(−ζr)` answer to compare against. Nothing else in chemistry
//! does: water, benzene and NaCl need *many* centres, and the coordinate system that fits many centres is none —
//! there is no prolate spheroidal frame with three foci. The basis that survives many centres is the Cartesian
//! Gaussian,
//!
//! ```text
//! g(r) = N (x − X)^i (y − Y)^j (z − Z)^k exp(−α |r − R|²),
//! ```
//!
//! because of one theorem: the product of two Gaussians on different centres is one Gaussian on a point between
//! them,
//!
//! ```text
//! exp(−α|r−A|²) exp(−β|r−B|²) = K exp(−γ|r−P|²),   γ = α+β,   P = (αA + βB)/γ,   K = exp(−αβ|A−B|²/γ),
//! ```
//!
//! which turns every integral over two centres into an integral over one. The polynomial factors ride along: a
//! product `(x−A)^i (x−B)^j` is expanded about `P` in Hermite Gaussians `Λ_t = (∂/∂P_x)^t exp(−γ|r−P|²)`, and the
//! coefficients `E_t^{ij}` of that expansion are what every integral in this file is made of.
//!
//! ## The coefficients, and not the polynomial
//!
//! `E_t^{ij}` are built by one three-term recurrence and every integral is then a dot product over them:
//!
//! ```text
//! E_t^{i+1,j} = (1/2γ) E_{t−1}^{i,j} + (P_x − A_x) E_t^{i,j} + (t+1) E_{t+1}^{i,j},
//! ```
//!
//! which is the statement `(x − A) = (x − P) + (P − A)` written in the Hermite basis. The `1/2γ` is a Hermite
//! Gaussian's width and the `(t+1)` is its derivative's; the mirror image in `j` uses `P_x − B_x` instead.
//!
//! ## Boys' function, and why it is here
//!
//! The nuclear attraction needs `F_m(t) = ∫₀¹ u^{2m} exp(−t u²) du`, which `core` does not have. The gate is its
//! own definition by Gauss–Legendre, which knows nothing about any recursion: the power series below `t = 6`,
//! where it does not cancel, and above it `F_0` from the error function's continued fraction plus the upward
//! recursion `F_{m+1} = [(2m+1)F_m − e^{−t}]/(2t)`. The boundary is where two error budgets cross — the series
//! loses `e^t`, and the recursion is stable only while `2t > 2m+1` — and it was measured rather than guessed:
//! worst case over `m ≤ 6` and `t ≤ 10⁴` is **2.7e−13**, and the gate holds the shipped code to 5e−13.
//!
//! ## What this rung leaves to the next
//!
//! The nuclear attraction here is `s`-only, and says so. Its angular case needs the Hermite–Coulomb integrals,
//! which are the same machinery the two-electron integral needs, so it arrives with B3.11b instead of being
//! derived twice. Overlap and kinetic are general in `i j k`: they need only `E_0`, and the recurrence at a higher
//! Hermite index supplies the derivative.

use helicity_dmath::{exp, fabs, pow, sqrt, PI};

/// The largest angular momentum any single Cartesian axis may carry. `6` covers `f` functions with room to spare,
/// and it is a compile-time bound so the tables below live on the stack with no allocation.
const MAX_L: usize = 6;

/// The largest Hermite index the tables hold: `i + j` with both at [`MAX_L`].
const MAX_T: usize = 2 * MAX_L;

/// `(2n−1)!!`, the odd double factorial, with `(−1)!! = 1` for `n = 0`.
fn odd_double_factorial(n: u32) -> f64 {
    let mut acc = 1.0;
    let mut k = 2 * n;
    while k > 1 {
        acc *= (k - 1) as f64;
        k -= 2;
    }
    acc
}

/// `x^n` for a small integer power, without the host `powf`. Only the gates need it; the integrator does not.
#[cfg(test)]
fn ipow(x: f64, n: u32) -> f64 {
    let mut acc = 1.0;
    let mut remaining = n;
    while remaining > 0 {
        acc *= x;
        remaining -= 1;
    }
    acc
}

/// A Cartesian Gaussian primitive, normalised to unit self-overlap:
/// `N (x−X)^i (y−Y)^j (z−Z)^k exp(−α|r−R|²)`.
#[derive(Clone, Copy, Debug)]
pub struct Primitive {
    pub centre: [f64; 3],
    pub alpha: f64,
    pub i: u32,
    pub j: u32,
    pub k: u32,
}

impl Primitive {
    /// An `s` primitive.
    pub const fn s(centre: [f64; 3], alpha: f64) -> Self {
        Self {
            centre,
            alpha,
            i: 0,
            j: 0,
            k: 0,
        }
    }

    /// The `p` primitive along `axis` (`0`, `1`, `2` for `x`, `y`, `z`).
    pub const fn p(centre: [f64; 3], alpha: f64, axis: u8) -> Self {
        Self {
            centre,
            alpha,
            i: if axis == 0 { 1 } else { 0 },
            j: if axis == 1 { 1 } else { 0 },
            k: if axis == 2 { 1 } else { 0 },
        }
    }

    /// The total angular momentum `i + j + k`.
    pub fn angular(&self) -> u32 {
        self.i + self.j + self.k
    }

    /// The powers of the three Cartesian factors, as an array.
    fn powers(&self) -> [u32; 3] {
        [self.i, self.j, self.k]
    }

    /// The normalisation constant of `(x−X)^i (y−Y)^j (z−Z)^k exp(−α|r−R|²)`:
    ///
    /// ```text
    /// N = (2α/π)^{3/4} (4α)^{(i+j+k)/2} / √[(2i−1)!! (2j−1)!! (2k−1)!!].
    /// ```
    pub fn norm(&self) -> f64 {
        normalisation(self.i, self.j, self.k, self.alpha)
    }
}

/// The normalisation constant of a primitive with powers `i j k` and exponent `alpha`; see [`Primitive::norm`].
pub fn normalisation(i: u32, j: u32, k: u32, alpha: f64) -> f64 {
    let angular = (i + j + k) as f64;
    pow(2.0 * alpha / PI, 0.75) * pow(4.0 * alpha, 0.5 * angular)
        / sqrt(odd_double_factorial(i) * odd_double_factorial(j) * odd_double_factorial(k))
}

/// `erfc(x)` for `x > 2`, from the continued fraction `√π e^{x²} erfc(x) = 1/(x + ½/(x + 1/(x + …)))`.
///
/// Evaluated backwards from a fixed depth rather than to a convergence test: the depth is a property of the
/// approximation, not of the argument, and at the smallest argument this is asked for (`x = √6 ≈ 2.45`) the
/// neglected tail is already below 1e−17 of the value.
fn erfc_fraction(x: f64) -> f64 {
    let mut k = x;
    let mut n = 80;
    while n >= 1 {
        k = x + (0.5 * n as f64) / k;
        n -= 1;
    }
    exp(-x * x) / (sqrt(PI) * k)
}

/// `F_m(t) = ∫₀¹ u^{2m} e^{−t u²} du`, the Boys function, for `m ≤ 6` and any `t ≥ 0`.
///
/// Two branches and the boundary is where their error budgets cross, not a tuned constant: the series
/// `Σ_k (−t)^k / (k! (2m + 2k + 1))` cancels by `e^t` and so is useless for large `t`, while the recursion
/// `F_{m+1} = [(2m+1)F_m − e^{−t}]/(2t)` is stable only while `2t > 2m+1`. At `t = 6` both hold to 1e−13.
pub fn boys(m: u32, t: f64) -> f64 {
    if t < 0.0 {
        return 0.0;
    }
    if t == 0.0 {
        return 1.0 / (2 * m + 1) as f64;
    }
    if t < 6.0 {
        let mut term = 1.0 / (2 * m + 1) as f64;
        let mut sum = term;
        let mut k = 0u32;
        while k < 80 {
            // term_{k+1} = term_k · (−t/(k+1)) · (2m + 2k + 1)/(2m + 2k + 3)
            term *= -t / (k + 1) as f64;
            term *= (2 * m + 2 * k + 1) as f64 / (2 * m + 2 * k + 3) as f64;
            sum += term;
            if fabs(term) < 1e-19 * fabs(sum) {
                break;
            }
            k += 1;
        }
        return sum;
    }
    // F₀ = ½√(π/t) erf(√t), and out here erf is 1 minus something tiny
    let x = sqrt(t);
    let mut value = 0.5 * sqrt(PI / t) * (1.0 - erfc_fraction(x));
    let mut k = 0;
    while k < m {
        value = ((2 * k + 1) as f64 * value - exp(-t)) / (2.0 * t);
        k += 1;
    }
    value
}

/// The product theorem, as `(P, γ, K)` — the centre, the exponent and the overlap exponential of the merged pair.
#[allow(clippy::needless_range_loop)] // the index is the Cartesian axis
fn product(a: &Primitive, b: &Primitive) -> ([f64; 3], f64, f64) {
    let gamma = a.alpha + b.alpha;
    let mut p = [0.0; 3];
    let mut separation = 0.0;
    for axis in 0..3 {
        p[axis] = (a.alpha * a.centre[axis] + b.alpha * b.centre[axis]) / gamma;
        let d = a.centre[axis] - b.centre[axis];
        separation += d * d;
    }
    (p, gamma, exp(-a.alpha * b.alpha / gamma * separation))
}

/// The Hermite coefficients `E_t^{ij}` for `t = 0 … i+j`, written into `out[0 ..=(i+j)]`.
///
/// Filled by total power, so that every right-hand side is already known: the row `a + b` needs only rows of
/// smaller total, and within the recurrence the `i` direction is used when `a > 0` and the `j` direction when the
/// power can only come from `b`. `pa` and `pb` are `P_x − A_x` and `P_x − B_x`.
pub fn hermite(i: u32, j: u32, pa: f64, pb: f64, gamma: f64, out: &mut [f64]) {
    let largest = if i > j { i } else { j };
    assert!(
        i as usize <= MAX_L && j as usize <= MAX_L,
        "angular momentum {} exceeds the compiled table",
        largest
    );
    let mut table = [[[0.0f64; MAX_T + 1]; MAX_L + 1]; MAX_L + 1];
    table[0][0][0] = 1.0;
    for a in 0..=(i as usize) {
        for b in 0..=(j as usize) {
            if a == 0 && b == 0 {
                continue;
            }
            for t in 0..=(a + b) {
                let mut value = 0.0;
                if a > 0 {
                    if t >= 1 {
                        value += table[a - 1][b][t - 1] / (2.0 * gamma);
                    }
                    value += pa * table[a - 1][b][t];
                    if t < a - 1 + b {
                        value += (t + 1) as f64 * table[a - 1][b][t + 1];
                    }
                } else {
                    if t >= 1 {
                        value += table[a][b - 1][t - 1] / (2.0 * gamma);
                    }
                    value += pb * table[a][b - 1][t];
                    if t < a + b - 1 {
                        value += (t + 1) as f64 * table[a][b - 1][t + 1];
                    }
                }
                table[a][b][t] = value;
            }
        }
    }
    let count = (i + j) as usize + 1;
    out[..count].copy_from_slice(&table[i as usize][j as usize][..count]);
}

/// Overlap `⟨a|b⟩` of two normalised primitives, on any two centres and at any angular momentum.
#[allow(clippy::needless_range_loop)] // the index is the Cartesian axis
pub fn overlap(a: &Primitive, b: &Primitive) -> f64 {
    let (p, gamma, k) = product(a, b);
    let mut e = [0.0; MAX_T + 1];
    let mut value = 1.0;
    for axis in 0..3 {
        hermite(
            a.powers()[axis],
            b.powers()[axis],
            p[axis] - a.centre[axis],
            p[axis] - b.centre[axis],
            gamma,
            &mut e,
        );
        value *= e[0];
    }
    a.norm() * b.norm() * k * pow(PI / gamma, 1.5) * value
}

/// `⟨a| −½∇² |b⟩`, from the same coefficients at one higher Hermite index.
///
/// `∂_x (x−A)^i e^{−α(x−A)²} = [i (x−A)^{i−1} − 2α (x−A)^{i+1}] e^{−α(x−A)²}` turns each Cartesian factor into
/// two, so one axis contributes four terms and the other two axes contribute their overlaps. `−½` makes the
/// leading `−2α·−2α` term `+4αβ/2`, which is why a normalised `s` has `3α/2`.
#[allow(clippy::needless_range_loop)] // the index is the Cartesian axis
pub fn kinetic(a: &Primitive, b: &Primitive) -> f64 {
    let (p, gamma, k) = product(a, b);
    let mut total = 0.0;
    for axis in 0..3 {
        let pa = p[axis] - a.centre[axis];
        let pb = p[axis] - b.centre[axis];
        let la = a.powers()[axis];
        let lb = b.powers()[axis];
        let mut e = [0.0; MAX_T + 1];
        let mut term = 0.0;
        if la >= 1 && lb >= 1 {
            hermite(la - 1, lb - 1, pa, pb, gamma, &mut e);
            term += (la * lb) as f64 * e[0];
        }
        if la >= 1 {
            hermite(la - 1, lb + 1, pa, pb, gamma, &mut e);
            term -= 2.0 * b.alpha * la as f64 * e[0];
        }
        if lb >= 1 {
            hermite(la + 1, lb - 1, pa, pb, gamma, &mut e);
            term -= 2.0 * a.alpha * lb as f64 * e[0];
        }
        hermite(la + 1, lb + 1, pa, pb, gamma, &mut e);
        term += 4.0 * a.alpha * b.alpha * e[0];
        // the two axes that are not differentiated contribute only their overlap
        for other in 0..3 {
            if other == axis {
                continue;
            }
            hermite(
                a.powers()[other],
                b.powers()[other],
                p[other] - a.centre[other],
                p[other] - b.centre[other],
                gamma,
                &mut e,
            );
            term *= e[0];
        }
        total += 0.5 * term;
    }
    a.norm() * b.norm() * k * pow(PI / gamma, 1.5) * total
}

/// `−Z ∫ a b / |r − C|`, for `s` primitives:
///
/// ```text
/// ∫ e^{−γ|r−P|²} / |r − C| d³r = (2π/γ) F₀(γ|P−C|²).
/// ```
///
/// The product theorem has already merged the two centres into `P`, so the whole statement is a distance. The
/// angular case needs the Hermite–Coulomb integrals and arrives with B3.11b; this one asserts its own domain
/// rather than returning a number it cannot defend.
#[allow(clippy::needless_range_loop)] // the index is the Cartesian axis
pub fn nuclear_s(a: &Primitive, b: &Primitive, charge: f64, c: [f64; 3]) -> f64 {
    assert!(
        a.angular() == 0 && b.angular() == 0,
        "the s-only nuclear attraction was asked for angular momentum; that case is B3.11b's"
    );
    let (p, gamma, k) = product(a, b);
    let mut distance = 0.0;
    for axis in 0..3 {
        let d = p[axis] - c[axis];
        distance += d * d;
    }
    -charge * a.norm() * b.norm() * k * (2.0 * PI / gamma) * boys(0, gamma * distance)
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::spheroid::gauss_legendre;
    use helicity_dmath::{cos, fmax, fmin, sin, sin_cos};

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

    /// A `1s` sitting on its nucleus: `−Z ∫e^{−2αr²}/r = −Z N² π/α`, exact in closed form. The displaced case is
    /// checked against an `erf` series, which shares nothing with the continued fraction inside [`boys`].
    #[test]
    fn the_nuclear_attraction_is_the_two_closed_forms() {
        for &alpha in &[0.5, 0.7, 1.9] {
            let a = Primitive::s([0.0, 0.0, 0.0], alpha);
            let n2 = a.norm() * a.norm();
            let at_nucleus = nuclear_s(&a, &a, 1.0, [0.0, 0.0, 0.0]);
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
            let numeric = nuclear_s(&a, &a, 1.0, [0.0, 0.0, r]);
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
            fabs(quad_nuclear + nuclear_s(&sa, &sb, 1.0, c)) / quad_nuclear < 1e-11,
            "nuclear quadrature {} vs {}",
            -quad_nuclear,
            nuclear_s(&sa, &sb, 1.0, c)
        );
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
        let at_origin = nuclear_s(&s0, &s0, 1.0, [0.0, 0.0, 0.0]);
        assert!(
            fabs(nuclear_s(&s2, &s2, 1.0, shift) - at_origin) < 1e-14,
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
}
