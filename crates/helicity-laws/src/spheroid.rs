//! Two-centre integrals for a diatomic, in prolate spheroidal coordinates — B3.5's engine.
//!
//! Every energy in this crate so far came from a one-*centre* expansion: the functions sat on one nucleus and the
//! two-electron integrals were a sum over `k` of `A_k R^k`. A molecule has two nuclei and the one-centre ladder
//! cannot reach the second focus, however long the sum gets. The coordinates that fit the problem are prolate
//! spheroidal, with the foci at the nuclei:
//!
//! ```text
//! λ = (r_A + r_B)/R ∈ [1, ∞),   μ = (r_A − r_B)/R ∈ [−1, 1],   dV = (R/2)³ (λ² − μ²) dλ dμ dφ
//! ```
//!
//! A 1s function on either centre is `exp(−ζ r_C)` with `r_A = (R/2)(λ + μ)`, `r_B = (R/2)(λ − μ)`, so the
//! basis is pointwise trivial. What is not trivial is `1/r₁₂`.
//!
//! ## The m = 0 term is the whole answer
//!
//! The φ-independent part of the addition theorem is
//!
//! ```text
//! ⟨1/r₁₂⟩ = (2/R) Σ_l (2l + 1) P_l(λ_<) Q_l(λ_>) P_l(μ₁) P_l(μ₂),
//! ```
//!
//! and that average is exactly what a two-electron integral needs: the densities are φ-independent, so the two φ
//! integrations annihilate every m ≠ 0 term. The sentence is conditional on that φ-independence, and B3.8 removes
//! the condition: a π density is not axisymmetric, and the m = 1 component of the same theorem — [`neumann_m`] —
//! is what its integrals need. B3.10b then joins the two: the two-electron integral is a sum over `m ≤ 2` of exact
//! azimuthal coefficients times those kernels, and `m = 0` with its `4π²` is the σ case that came first.
//!
//! It is *not* the pointwise distance — at Δφ = 0 every m contributes, and
//! comparing the series to `1/|r₁ − r₂|` there is a mistake this file made once. Compared after averaging over Δφ,
//! the two agree to the last bit, and that is what `the_kernel_is_the_angle_average` tests. The series is then
//! converged to 1e−12 by `L_MAX`; it is the quadrature, never the sum, that sets the accuracy here.
//!
//! ## Two numerical details carry the digits
//!
//! `Q_l` must not come from the forward recurrence (it carries the growing `P_l` solution, and is worthless by
//! l ≈ 20) nor from `P_l L/2 − W_{l−1}` (which subtracts numbers of order `λ^l` to leave one of order
//! `λ^(−l−1)`). `Q_l` is the *minimal* solution of the three-term recurrence for λ > 1, so the stable direction is
//! downward: Miller's algorithm, normalised on `Q₀ = ln((λ+1)/(λ−1))/2`.
//!
//! The kernel `P_l(λ_<) Q_l(λ_>)` carries a kink along `λ₁ = λ₂` and a logarithm at the corner `λ = 1`, and a
//! square Gauss grid resolves those at O(n⁻²) and O(n⁻³). Integrating each triangle of the (λ₁, λ₂) square
//! separately, measuring the pair from the corner as `r = λ_> − 1` and `ρ = λ_> − λ_<`, and substituting
//! `r = exp(t)`, costs a unit Jacobian and buys an analytic integrand: the logarithm becomes `ln(2 + r) − t`,
//! linear in the node coordinate. The measured convergence is better than `n⁻¹⁶` per doubling of the rule, so the
//! quadrature error is a stated budget rather than a hidden one — see [`h2`](crate::h2) for the number.
//!
//! ## What an angular factor costs
//!
//! An s-only basis cannot polarise: it has no way to put density between the nuclei rather than on them, and at
//! `R = 1.4` that costs 14 kJ/mol of binding energy. The cheapest function that can is a `2p_σ`,
//! `(z − z_C) exp(−ζ r_C)`, which is still φ-independent and so keeps the whole `m = 0` kernel above. Both new
//! pieces are local: the function gains a factor `(z − z_C)^k`, and its gradient gains a second part, because
//! `∇[(z − z_C) f(r)] = f ẑ − ζ (z − z_C) f r̂`. A gradient with an `ẑ` component makes the kinetic energy a sum of
//! four terms, not one:
//!
//! ```text
//! 2T = ∫ [ A_a A_b (r̂_a·r̂_b) + A_a B_b (r̂_a·ẑ) + B_a A_b (r̂_b·ẑ) + B_a B_b ] dV,
//! ```
//!
//! with `A` the radial part and `B` the axial part of each gradient, and `(r̂_C·ẑ) = (z − z_C)/r_C` on each centre's
//! own radius. Dropping the three terms that involve a unit vector keeps the s-only answer and returns `ζ²/2` for
//! `T_pp/S_pp` — which is the *correct* value, so that is not where the error shows; see the identities test.
//! The one thing that does break, silently, is sign bookkeeping: the reflection that swaps the centres sends
//! `p_A` to `−p_B`, so an adaptor that adds p functions on the two centres is ungerade and cannot mix with σ_g.

use helicity_dmath::{cos, exp, fabs, fmax, fmin, ipow, ln, sqrt, PI};

/// Where the Neumann series is truncated. Twenty is converged to 1e−12 on every geometry in the tests; the extra
/// four are there so that the statement survives a tighter geometry rather than being tuned to the one tested.
pub const L_MAX: usize = 24;

/// The largest rule any [`Order`] may ask for. Arrays are sized by this and only the first `n_*` entries are used,
/// which is what lets the same code run a coarse test and the production rule without two implementations.
pub const N_MAX: usize = 96;

/// How many nodes each axis gets. The one-electron integrals are converged far below these numbers; the
/// two-electron ones are not, which is why the energy a caller sees depends on the order and the docs quote it.
#[derive(Clone, Copy, Debug)]
pub struct Order {
    pub n_lam: usize,
    pub n_mu: usize,
    pub n_t: usize,
    pub n_s: usize,
}

/// The production rule.
pub const DEFAULT: Order = Order {
    n_lam: 96,
    n_mu: 64,
    n_t: 64,
    n_s: 64,
};

/// The rule a geometry scan can afford: three separations means twelve of these, and its energy error is 2e−6 —
/// an order below the curvature a bond length is read off.
pub const SURVEY: Order = Order {
    n_lam: 72,
    n_mu: 48,
    n_t: 48,
    n_s: 48,
};

/// Enough for structure, not for numbers: the energies it returns sit within 5e−3 Ha of [`DEFAULT`]'s.
pub const MEDIUM: Order = Order {
    n_lam: 72,
    n_mu: 48,
    n_t: 32,
    n_s: 32,
};

/// Structural checks only.
pub const COARSE: Order = Order {
    n_lam: 48,
    n_mu: 32,
    n_t: 16,
    n_s: 16,
};

/// A Slater function on one of the two centres: `r^q (z − z_C)^k w exp(−ζ r_C)`, unnormalised, as everywhere else
/// in this crate. `(q, k) = (0, 0)` is 1s, `(0, 1)` is `2p_σ`, and a π function is `w = x` or `w = y`, which in
/// cylindrical coordinates about the axis is `ρ cos φ` or `ρ sin φ`.
///
/// The transverse factor is a *power of a Cartesian coordinate*, not a bare `cos φ`, and the difference is not
/// cosmetic: `exp(−ζr) cos φ` is direction-dependent on the axis, its `φ̂` gradient component goes like `1/ρ`, and
/// its kinetic energy diverges logarithmically. `x exp(−ζr)` is a `p_x` orbital, and its integrals are finite and
/// have closed forms — see `the_pi_one_electron_integrals_have_closed_forms`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slater {
    pub centre: u8,
    pub zeta: f64,
    /// Power of the radius.
    pub q: u32,
    /// Power of the axial offset `z − z_C`.
    pub k: u32,
    /// Transverse factor: 0 for σ (none), 1 for `x` (π_x), 2 for `y` (π_y).
    pub w: u8,
}

impl Slater {
    /// A 1s function, which is what every caller of this file's one-electron integrals had before B3.6.
    pub const fn new(centre: u8, zeta: f64) -> Self {
        Self {
            centre,
            zeta,
            q: 0,
            k: 0,
            w: 0,
        }
    }

    /// An unspecified radial power and one axial power: `axial(0, ζ, 1)` is a `2p_σ` pointing along `+z`.
    pub const fn axial(centre: u8, zeta: f64, k: u32) -> Self {
        Self {
            centre,
            zeta,
            q: 0,
            k,
            w: 0,
        }
    }

    /// A π function: `x exp(−ζ r_C)` for `transverse = 1`, `y exp(−ζ r_C)` for `transverse = 2`.
    pub const fn pi(centre: u8, zeta: f64, transverse: u8) -> Self {
        Self {
            centre,
            zeta,
            q: 0,
            k: 0,
            w: transverse,
        }
    }
}

/// `∫ dφ` of the product of two transverse factors over a full turn: `2π` for two σ factors, `π` for two of the
/// same π kind (the `∫cos²φ`), and zero for any mixed pair. This one table is the whole azimuthal content of the
/// one-electron integrals.
pub fn phi_overlap(a: u8, b: u8) -> f64 {
    if a == 0 && b == 0 {
        2.0 * PI
    } else if a == b {
        PI
    } else {
        0.0
    }
}

/// `∫₀^{2π} cos(mφ) az_a az_b dφ`, with `az` the transverse factor: `1` for σ, `cos φ` for `x`, `sin φ` for `y`.
///
/// These are the Fourier coefficients of a pair density's azimuth, and they are the only place a π function enters
/// the two-electron integral: `cos²φ = ½ + ½cos 2φ` is why `m = 2` is needed and why nothing above it is. A pair of
/// two different π kinds integrates to zero at every `m` under the cosine, which is the σ–π orthogonality again.
pub fn azimuthal_cos(a: u8, b: u8, m: usize) -> f64 {
    let (first, second) = if a <= b { (a, b) } else { (b, a) };
    match (first, second, m) {
        (0, 0, 0) => 2.0 * PI,
        (0, 1, 1) => PI,
        (1, 1, 0) | (2, 2, 0) => PI,
        (1, 1, 2) => 0.5 * PI,
        (2, 2, 2) => -0.5 * PI,
        _ => 0.0,
    }
}

/// `∫₀^{2π} sin(mφ) az_a az_b dφ`. Two entries, and both of them matter.
///
/// `σ·y` is the entire `m = 1` content of a σ–π_y pair — the cosine table is zero there, because `sin φ` has no
/// `cos(mφ)` component at all — so a π_y density reaches the two-electron integral through this table alone, while
/// its π_x twin reaches it through [`azimuthal_cos`]. Missing that entry is the mistake B3.10b shipped and its
/// symmetry gate caught: the x and y versions of one integral differed by a fifth of a hartree.
///
/// `x·y` is `½sin 2φ`, which is why `(π_x π_y|π_x π_y)` — a genuine Coulomb integral — is not zero.
pub fn azimuthal_sin(a: u8, b: u8, m: usize) -> f64 {
    let (first, second) = if a <= b { (a, b) } else { (b, a) };
    match (first, second, m) {
        (0, 2, 1) => PI,
        (1, 2, 2) => 0.5 * PI,
        _ => 0.0,
    }
}

/// `n`-point Gauss–Legendre nodes and weights on `[a, b]`, by Newton on `P_n`.
///
/// The initial guesses are the cosine estimates; Newton then converges in four or five steps to the last bit. The
/// weights come from the derivative at the root, `w = 2/((1 − z²) P_n′(z)²)`, so the rule is exact for polynomials
/// up to degree `2n − 1` by construction rather than by luck.
pub fn gauss_legendre(n: usize, a: f64, b: f64, x: &mut [f64], w: &mut [f64]) {
    for i in 0..n {
        let mut z = cos(PI * (i as f64 + 0.75) / (n as f64 + 0.5));
        let mut derivative = 1.0;
        for _ in 0..100 {
            // P_n(z) and P_n'(z) by the three-term recurrence
            let mut p_prev = 1.0;
            let mut p_cur = z;
            for k in 2..=n {
                let kf = k as f64;
                let p_next = ((2.0 * kf - 1.0) * z * p_cur - (kf - 1.0) * p_prev) / kf;
                p_prev = p_cur;
                p_cur = p_next;
            }
            derivative = n as f64 * (z * p_cur - p_prev) / (z * z - 1.0);
            let delta = -p_cur / derivative;
            z += delta;
            if fabs(delta) < 1e-16 {
                break;
            }
        }
        x[i] = a + 0.5 * (b - a) * (z + 1.0);
        w[i] = (b - a) / ((1.0 - z * z) * derivative * derivative);
    }
}

/// `P_l(x)` for `l = 0..=lmax`, forward recurrence. Stable for `x > 1`, which is where it is used.
pub fn legendre_p(x: f64, lmax: usize, out: &mut [f64]) {
    out[0] = 1.0;
    if lmax == 0 {
        return;
    }
    out[1] = x;
    for l in 2..=lmax {
        let lf = l as f64;
        out[l] = ((2.0 * lf - 1.0) * x * out[l - 1] - (lf - 1.0) * out[l - 2]) / lf;
    }
}

/// `Q_l(x)` for `l = 0..=lmax`, `x > 1`, by Miller's backward recurrence and normalised on `Q₀`.
pub fn legendre_q(x: f64, lmax: usize, out: &mut [f64]) {
    let start = lmax + 40;
    let mut q_next = 0.0; // Q_(start+1) = 0, an arbitrary start that the downward pass washes out
    let mut q_cur = 1.0; // Q_start = 1, rescaled at the end
    let mut l = start;
    while l >= 1 {
        let lf = l as f64;
        let q_prev = ((2.0 * lf + 1.0) * x * q_cur - (lf + 1.0) * q_next) / lf;
        if l - 1 <= lmax {
            out[l - 1] = q_prev;
        }
        q_next = q_cur;
        q_cur = q_prev;
        l -= 1;
    }
    let scale = 0.5 * ln((x + 1.0) / (x - 1.0)) / out[0];
    for value in out[..=lmax].iter_mut() {
        *value *= scale;
    }
}

/// The quadrature for one separation: the coordinates, the weights, and `P_l(μ)` at every μ node.
#[derive(Clone, Copy)]
pub struct Spheroid {
    pub r: f64,
    pub lam_max: f64,
    pub order: Order,
    lam: [f64; N_MAX],
    w_lam: [f64; N_MAX],
    mu: [f64; N_MAX],
    w_mu: [f64; N_MAX],
}

impl Spheroid {
    /// Builds the rule for separation `r`. `zeta_min` sets the box: the density decays like
    /// `exp(−(ζ_a + ζ_b) R λ/2)`, so `λ_max = 1 + 60/(ζ_min R)` keeps the truncation below 1e−20 of the norm.
    pub fn new(r: f64, zeta_min: f64, order: Order) -> Self {
        let lam_max = 1.0 + 60.0 / (zeta_min * r);
        let mut this = Self {
            r,
            lam_max,
            order,
            lam: [0.0; N_MAX],
            w_lam: [0.0; N_MAX],
            mu: [0.0; N_MAX],
            w_mu: [0.0; N_MAX],
        };
        gauss_legendre(order.n_mu, -1.0, 1.0, &mut this.mu, &mut this.w_mu);
        // One-electron λ rule. The first panel takes λ from 1 to 2 with λ = 1 + exp(s), which turns the logarithm
        // at λ = 1 into a linear function of s; the second is ordinary Gauss–Legendre, where the tail lives.
        let n1 = order.n_lam / 3;
        let n2 = order.n_lam - n1;
        let mut t = [0.0; N_MAX];
        let mut wt = [0.0; N_MAX];
        gauss_legendre(n1, -33.0, 0.0, &mut t, &mut wt);
        for i in 0..n1 {
            let e = exp(t[i]);
            this.lam[i] = 1.0 + e;
            this.w_lam[i] = wt[i] * e;
        }
        gauss_legendre(n2, 2.0, lam_max, &mut t, &mut wt);
        this.lam[n1..(n2 + n1)].copy_from_slice(&t[..n2]);
        this.w_lam[n1..(n2 + n1)].copy_from_slice(&wt[..n2]);
        this
    }

    /// The two distances from a point to the nuclei.
    fn radii(&self, lam: f64, mu: f64) -> (f64, f64) {
        let h = 0.5 * self.r;
        (h * (lam + mu), h * (lam - mu))
    }

    /// `z − z_C` for a point at `(λ, μ)`, with `z = (R/2) λ μ` and the nuclei at `z_C = ∓R/2`.
    fn axial_offset(&self, centre: u8, lam: f64, mu: f64) -> f64 {
        let h = 0.5 * self.r;
        let z = h * lam * mu;
        if centre == 0 {
            z + h
        } else {
            z - h
        }
    }

    /// The cylindrical radius `ρ` of a point at `(λ, μ)`, which is `√(x² + y²)`.
    fn cyl_rho(&self, lam: f64, mu: f64) -> f64 {
        let h = 0.5 * self.r;
        h * sqrt(fabs((lam * lam - 1.0) * (1.0 - mu * mu)))
    }

    /// The φ-free part of a Slater function: `r^q (z − z_C)^k exp(−ζ r_C)`. What is left of `χ` after the
    /// transverse factor `ρ^w` and its azimuth are taken out.
    fn u(&self, f: Slater, lam: f64, mu: f64) -> f64 {
        let (r_a, r_b) = self.radii(lam, mu);
        let r = if f.centre == 0 { r_a } else { r_b };
        let dz = self.axial_offset(f.centre, lam, mu);
        ipow(r, f.q) * ipow(dz, f.k) * exp(-f.zeta * r)
    }

    /// `χ` divided by its azimuth: `ρ^w u`. The φ dependence is a pure `cos φ` or `sin φ` and is carried by
    /// [`phi_overlap`] in every integral that follows.
    fn chi(&self, f: Slater, lam: f64, mu: f64) -> f64 {
        let transverse = if f.w == 0 { 0 } else { 1 };
        self.u(f, lam, mu) * ipow(self.cyl_rho(lam, mu), transverse)
    }

    /// `(A, B)` with `∇χ = A r̂_C + B ẑ`, for `χ = f(r) (z − z_C)^k`: the product rule gives `A = f′ P` and
    /// `B = f P′`. For `k = 0` the axial part vanishes and the radial part is the s-only derivative.
    fn grad_parts(&self, f: Slater, lam: f64, mu: f64) -> (f64, f64) {
        let (r_a, r_b) = self.radii(lam, mu);
        let r = if f.centre == 0 { r_a } else { r_b };
        let dz = self.axial_offset(f.centre, lam, mu);
        let e = exp(-f.zeta * r);
        let radial = ipow(r, f.q) * e;
        // `q r^(q−1) − ζ r^q`; at `q = 0` the coefficient is zero anyway, and the saturating subtraction keeps a
        // `r^(−1)` out of the expression rather than trusting it to cancel.
        let power_term = f.q as f64 * ipow(r, f.q.saturating_sub(1));
        let radial_prime = (power_term - f.zeta * ipow(r, f.q)) * e;
        let axial = ipow(dz, f.k);
        let axial_prime = f.k as f64 * ipow(dz, f.k.saturating_sub(1));
        (radial_prime * axial, radial * axial_prime)
    }

    /// A pair density times the volume factor: `χ_a χ_b (λ² − μ²)`, which is what every two-electron sum needs.
    fn rho(&self, a: Slater, b: Slater, lam: f64, mu: f64) -> f64 {
        self.chi(a, lam, mu) * self.chi(b, lam, mu) * (lam * lam - mu * mu)
    }

    /// Overlap of two Slater functions on any two centres.
    pub fn overlap(&self, a: Slater, b: Slater) -> f64 {
        let h = 0.5 * self.r;
        let mut total = 0.0;
        for i in 0..self.order.n_lam {
            let lam = self.lam[i];
            for j in 0..self.order.n_mu {
                let mu = self.mu[j];
                let weight = self.w_lam[i] * self.w_mu[j] * (lam * lam - mu * mu);
                total += weight * self.chi(a, lam, mu) * self.chi(b, lam, mu);
            }
        }
        phi_overlap(a.w, b.w) * h * h * h * total
    }

    /// `½∫∇χ_a·∇χ_b`.
    ///
    /// A σ function's gradient is `A r̂_C + B ẑ`, so for two of them the integrand is four terms; the two centre
    /// unit vectors satisfy `r̂_A·r̂_B = (λ² + μ² − 2)/(λ² − μ²)`, and each `r̂_C·ẑ` is that centre's own
    /// `(z − z_C)/r_C`.
    ///
    /// A π function adds a transverse gradient, `∇(x u) = x̂ u + x ∇u`, and that is three more terms: `x̂·x̂ = 1`
    /// times `u_a u_b`, and the two cross terms where the transverse unit vector meets the other function's radial
    /// gradient, `x̂·r̂_b = x/r_b`. The `φ̂` component that made the naive `cos φ` ansatz divergent is *not* here:
    /// because the transverse factor is a Cartesian power, its gradient is a constant vector and there is no `1/ρ`
    /// anywhere.
    #[allow(clippy::needless_range_loop)]
    pub fn kinetic(&self, a: Slater, b: Slater) -> f64 {
        let h = 0.5 * self.r;
        let mut total = 0.0;
        let transverse_dot = if a.w == b.w && a.w != 0 { 1.0 } else { 0.0 };
        let trans_a = if a.w == 0 { 0.0 } else { 1.0 };
        let trans_b = if b.w == 0 { 0.0 } else { 1.0 };
        let azimuth = phi_overlap(a.w, b.w);
        for i in 0..self.order.n_lam {
            let lam = self.lam[i];
            for j in 0..self.order.n_mu {
                let mu = self.mu[j];
                let (r_a, r_b) = self.radii(lam, mu);
                let rho = self.cyl_rho(lam, mu);
                let (radial_a, axial_a) = self.grad_parts(a, lam, mu);
                let (radial_b, axial_b) = self.grad_parts(b, lam, mu);
                let pow_a = if a.w == 0 { 0 } else { 1 };
                let pow_b = if b.w == 0 { 0 } else { 1 };
                let centre_dot = if a.centre == b.centre {
                    1.0
                } else {
                    (lam * lam + mu * mu - 2.0) / (lam * lam - mu * mu)
                };
                let ra = if a.centre == 0 { r_a } else { r_b };
                let rb = if b.centre == 0 { r_a } else { r_b };
                let a_dot_z = self.axial_offset(a.centre, lam, mu) / ra;
                let b_dot_z = self.axial_offset(b.centre, lam, mu) / rb;
                // u_a u_b, the φ-free parts without their ρ powers
                let ua = self.u(a, lam, mu);
                let ub = self.u(b, lam, mu);
                // the four σ terms, now carrying the transverse powers
                let axial_part = radial_a * radial_b * centre_dot
                    + radial_a * axial_b * a_dot_z
                    + axial_a * radial_b * b_dot_z
                    + axial_a * axial_b;
                let mut dot = azimuth * ipow(rho, pow_a + pow_b) * axial_part;
                if transverse_dot != 0.0 {
                    dot += 2.0 * PI * transverse_dot * ua * ub;
                }
                // The cross terms exist only if *that* function has a transverse factor to differentiate. Adding
                // them unconditionally is the bug this cost: a 1s pair gained a `ρ/r` term and every σ energy in
                // the battery moved.
                if trans_a != 0.0 {
                    dot += azimuth * ua * radial_b * ipow(rho, 1 + pow_b) / rb;
                }
                if trans_b != 0.0 {
                    dot += azimuth * ub * radial_a * ipow(rho, 1 + pow_a) / ra;
                }
                total += self.w_lam[i] * self.w_mu[j] * (lam * lam - mu * mu) * dot;
            }
        }
        0.5 * h * h * h * total
    }

    /// `−⟨χ_a|1/r_C|χ_b⟩`, the attraction of the overlap density to the nucleus on `centre`.
    pub fn attraction(&self, a: Slater, b: Slater, centre: u8) -> f64 {
        let h = 0.5 * self.r;
        let mut total = 0.0;
        for i in 0..self.order.n_lam {
            let lam = self.lam[i];
            for j in 0..self.order.n_mu {
                let mu = self.mu[j];
                let (r_a, r_b) = self.radii(lam, mu);
                let r = if centre == 0 { r_a } else { r_b };
                let weight = self.w_lam[i] * self.w_mu[j] * (lam * lam - mu * mu);
                total += weight * self.chi(a, lam, mu) * self.chi(b, lam, mu) / r;
            }
        }
        -phi_overlap(a.w, b.w) * h * h * h * total
    }

    /// `(ab|cd)`, by the `m`-summed addition theorem.
    ///
    /// A σ basis never needs more than `m = 0`: both densities are φ-independent and the two φ integrations
    /// annihilate every other term. A π function ends that, and it stops at `m = 2`, because a π factor is a
    /// Cartesian power — `x² = ρ²cos²φ = ½ρ²(1 + cos 2φ)` — and no product of two basis factors carries anything
    /// above the second frequency. So
    ///
    /// ```text
    /// (ab|cd) = Σ_m [A_m(ab) A_m(cd) + B_m(ab) B_m(cd)] K_m(ab, cd),   m = 0, 1, 2,
    /// ```
    ///
    /// with `A_m` and `B_m` the exact azimuthal integrals of [`azimuthal_cos`] and [`azimuthal_sin`] and `K_m` the
    /// kernel of [`neumann_m`] integrated against the two pair densities. At `m = 0` the coefficient is
    /// `A_0(σσ)² = 4π²`, which is precisely the constant this function used to carry — so the sum generalises the
    /// σ code rather than replacing it, and the σ ERIs come back where they were.
    ///
    /// Each triangle of the `(λ₁, λ₂)` square is visited separately, because `P_l^m` takes the smaller λ and `Q_l^m`
    /// the larger whichever electron comes first. The substitution is described in the module docs; the weights
    /// carry `r² ds dt`, the Jacobian of `dλ_< dλ_> = dρ dr = r ds dr` with `r = exp(t)`.
    #[allow(clippy::needless_range_loop)]
    pub fn eri(&self, a: Slater, b: Slater, c: Slater, d: Slater) -> f64 {
        let mut total = 0.0;
        for m in 0..=2 {
            let mut coef = azimuthal_cos(a.w, b.w, m) * azimuthal_cos(c.w, d.w, m);
            coef += azimuthal_sin(a.w, b.w, m) * azimuthal_sin(c.w, d.w, m);
            if coef == 0.0 {
                continue;
            }
            total += coef * self.kernel(a, b, c, d, m);
        }
        total
    }

    /// `K_m` for one pair of densities: the `m`-th term of the addition theorem, integrated over both electrons,
    /// with the `c_m` factor (`1` at `m = 0`, `2` above it) and the `[(l − m)!/(l + m)!]²` weight folded in.
    ///
    /// `P_l^m(μ)` is tabulated once per kernel call, because it does not depend on λ at all; the λ side cannot be
    /// hoisted the same way, since `P_l^m(λ_<) Q_l^m(λ_>)` changes at every node.
    #[allow(clippy::needless_range_loop)]
    fn kernel(&self, a: Slater, b: Slater, c: Slater, d: Slater, m: usize) -> f64 {
        let n_t = self.order.n_t;
        let n_s = self.order.n_s;
        let n_mu = self.order.n_mu;
        let t_lo = -33.0;
        let t_hi = ln(self.lam_max - 1.0);
        let mut t = [0.0; N_MAX];
        let mut wt = [0.0; N_MAX];
        gauss_legendre(n_t, t_lo, t_hi, &mut t, &mut wt);
        let mut s = [0.0; N_MAX];
        let mut ws = [0.0; N_MAX];
        gauss_legendre(n_s, 0.0, 1.0, &mut s, &mut ws);
        let mut p_mu = [[0.0; L_MAX + 1]; N_MAX];
        for q in 0..n_mu {
            legendre_p_mu_m(self.mu[q], L_MAX, m, &mut p_mu[q]);
        }

        let mut acc = [0.0; L_MAX + 1];
        let mut p_less = [0.0; L_MAX + 1];
        let mut q_more = [0.0; L_MAX + 1];
        let mut total = 0.0;
        for swap in 0..2 {
            for value in acc.iter_mut() {
                *value = 0.0;
            }
            for i in 0..n_t {
                let radius = exp(t[i]);
                for j in 0..n_s {
                    let lam_less = 1.0 + radius - s[j] * radius;
                    let lam_more = 1.0 + radius;
                    let weight = wt[i] * ws[j] * radius * radius;
                    let (lam1, lam2) = if swap == 0 {
                        (lam_less, lam_more)
                    } else {
                        (lam_more, lam_less)
                    };
                    let mut f1 = [0.0; N_MAX];
                    let mut f2 = [0.0; N_MAX];
                    for q in 0..n_mu {
                        f1[q] = self.rho(a, b, lam1, self.mu[q]);
                        f2[q] = self.rho(c, d, lam2, self.mu[q]);
                    }
                    legendre_p_lambda_m(fmax(lam_less, 1.0), L_MAX, m, &mut p_less);
                    legendre_q_m(lam_more, L_MAX, m, &mut q_more);
                    for l in m..=L_MAX {
                        let mut s1 = 0.0;
                        let mut s2 = 0.0;
                        for q in 0..n_mu {
                            s1 += self.w_mu[q] * f1[q] * p_mu[q][l];
                            s2 += self.w_mu[q] * f2[q] * p_mu[q][l];
                        }
                        acc[l] += weight * s1 * s2 * p_less[l] * q_more[l];
                    }
                }
            }
            for l in m..=L_MAX {
                // [(l − m)!/(l + m)!] as a product of reciprocals: no factorial table, no overflow
                let mut ratio = 1.0;
                for j in (l + 1 - m)..=(l + m) {
                    ratio /= j as f64;
                }
                let mut coeff = (2 * l + 1) as f64 * ratio * ratio;
                if m > 0 {
                    coeff *= 2.0;
                }
                total += coeff * acc[l];
            }
        }
        let h = 0.5 * self.r;
        let h3 = h * h * h;
        total * h3 * h3 * (2.0 / self.r)
    }
}

/// The angle average of `1/r₁₂` at a pair of points, computed from Cartesian distances rather than from the series.
///
/// This exists because it is the only independent statement of what the kernel is: the series can be wrong in a way
/// that is invisible when both sides of a comparison come from the same expansion.
pub fn angle_average(lam1: f64, mu1: f64, lam2: f64, mu2: f64, r: f64, samples: usize) -> f64 {
    let h = 0.5 * r;
    let z1 = h * lam1 * mu1;
    let rho1 = h * sqrt((lam1 * lam1 - 1.0) * (1.0 - mu1 * mu1));
    let z2 = h * lam2 * mu2;
    let rho2 = h * sqrt((lam2 * lam2 - 1.0) * (1.0 - mu2 * mu2));
    let mut total = 0.0;
    for k in 0..samples {
        let phi = 2.0 * PI * (k as f64 + 0.5) / samples as f64;
        let (sin_phi, cos_phi) = helicity_dmath::sin_cos(phi);
        let dx = rho1 - rho2 * cos_phi;
        let dy = rho2 * sin_phi;
        let dz = z1 - z2;
        total += 1.0 / sqrt(dx * dx + dy * dy + dz * dz);
    }
    total / samples as f64
}

/// The same average, from the m = 0 Neumann series.
pub fn neumann(lam1: f64, mu1: f64, lam2: f64, mu2: f64, r: f64, lmax: usize) -> f64 {
    let (less, more, p1_mu, p2_mu) = if lam1 <= lam2 {
        (lam1, lam2, mu1, mu2)
    } else {
        (lam2, lam1, mu2, mu1)
    };
    let mut p_less = [0.0; L_MAX + 1];
    let mut q_more = [0.0; L_MAX + 1];
    let mut p_a = [0.0; L_MAX + 1];
    let mut p_b = [0.0; L_MAX + 1];
    // `fmin` rather than `.min()`: the latter is a host method and rule 1 does not care that it is arithmetic.
    let degree = fmin(lmax as f64, L_MAX as f64) as usize;
    legendre_p(less, degree, &mut p_less);
    legendre_q(more, degree, &mut q_more);
    legendre_p(p1_mu, degree, &mut p_a);
    legendre_p(p2_mu, degree, &mut p_b);
    let mut total = 0.0;
    for l in 0..=degree {
        total += (2 * l + 1) as f64 * p_less[l] * q_more[l] * p_a[l] * p_b[l];
    }
    2.0 * total / r
}

/// `P_l^m(λ)` for `λ > 1`: the continuation the addition theorem uses on the λ axis, with no Condon–Shortley phase.
///
/// `P_l^m = (λ²−1)^{m/2} d^m P_l/dλ^m`, seeded at `l = m` with `(2m−1)!!(λ²−1)^{m/2}` and carried up in `l` by the
/// three-term recurrence. The μ-axis routine below cannot be reused: its `√(1−μ²)` is imaginary here, and the
/// continuation drops the `(−1)^m` that the `|x| ≤ 1` definition carries. The two axes therefore run with
/// *different* phase conventions, and that is not a choice — the μ axis needs the Condon–Shortley sign because it
/// is the `cos θ` of the usual spherical harmonic, the λ axis does not because it is the analytic continuation
/// past `λ = 1`. Which combination the addition theorem wants is settled by the Fourier gate below, not by
/// argument. At `m = 1` this reduces to `−l(P_{l−1} − λ P_l)/√(λ²−1)`, which is what B3.8 shipped.
pub fn legendre_p_lambda_m(x: f64, lmax: usize, m: usize, out: &mut [f64]) {
    for slot in out.iter_mut().take(lmax + 1) {
        *slot = 0.0;
    }
    if m > lmax {
        return;
    }
    // `fmax(…, 0)`: the λ nodes are built as `1 + r − sr`, which cancels to one ulp *below* one at small `r`, and
    // `(x² − 1)^{m/2}` there is a rounding artefact rather than an imaginary number. The prototype behind B3.10b
    // stopped on this as a `math domain error`; unclamped, it would have been a NaN that only some orders reach.
    let rad = sqrt(fmax(x * x - 1.0, 0.0));
    let mut pmm = 1.0;
    for k in 1..=m {
        pmm *= (2 * k - 1) as f64 * rad;
    }
    out[m] = pmm;
    if lmax > m {
        out[m + 1] = x * (2 * m + 1) as f64 * pmm;
        for l in (m + 2)..=lmax {
            out[l] = (((2 * l - 1) as f64) * x * out[l - 1] - ((l + m - 1) as f64) * out[l - 2])
                / ((l - m) as f64);
        }
    }
}

/// `P_l^m(μ)` for `|μ| ≤ 1`, with the Condon–Shortley phase: `(−1)^m (1−μ²)^{m/2} d^m P_l/dμ^m`.
///
/// The sign is the entire difference from the λ routine above, and the Fourier gate is what found it: using this
/// axis's convention on both flips every `m = 1` row by exactly `−1`.
pub fn legendre_p_mu_m(x: f64, lmax: usize, m: usize, out: &mut [f64]) {
    for slot in out.iter_mut().take(lmax + 1) {
        *slot = 0.0;
    }
    if m > lmax {
        return;
    }
    let rad = sqrt(1.0 - x * x);
    let mut pmm = 1.0;
    for k in 1..=m {
        pmm *= -((2 * k - 1) as f64) * rad;
    }
    out[m] = pmm;
    if lmax > m {
        out[m + 1] = x * (2 * m + 1) as f64 * pmm;
        for l in (m + 2)..=lmax {
            out[l] = (((2 * l - 1) as f64) * x * out[l - 1] - ((l + m - 1) as f64) * out[l - 2])
                / ((l - m) as f64);
        }
    }
}

/// `Q_l^m(x)` for `x > 1`, any `m`, from the derived `m`-upward identity.
///
/// `Q_l^1` had a one-line identity behind it — differentiate the `l`-recurrence once. Carrying `Q_l′` and `Q_l″`
/// down Miller's recurrence instead was tried first and fails for a reason worth keeping (see B3.8): the
/// derivative components are *driven* by the value component, so starting them at zero leaves a contamination
/// that decays only like the subdominant solution.
///
/// For `m ≥ 2` there is still a one-line identity, and it is derived rather than recalled. From
///
/// ```text
/// (x² − 1) dQ_l^m/dx = l x Q_l^m − (l + m) Q_{l−1}^m           (the derivative identity, valid for any m)
/// Q_l^{m+1} = [m x Q_l^m − (x² − 1) dQ_l^m/dx] / √(x² − 1)     (differentiate Q_l^m = (−1)^m (x²−1)^{m/2} d^m Q_l)
/// ```
///
/// comes `Q_l^{m+1} = [(l + m) Q_{l−1}^m − (l − m) x Q_l^m] / √(x² − 1)`. At `m = 0` that is exactly the `Q_l^1`
/// line B3.8 shipped, which checks the derivation by construction; the check on `m = 2` is the Fourier gate.
/// Two wrong identities were tried before this one — iterating the `m = 1` form in `m`, and the `μ`-upward
/// recurrence — and both miss `m = 2` by 70 %, so guessing here is not a viable method.
///
/// It is done column by column because `Q_l^{m+1}` needs `Q_{l−1}^m` and `Q_l^m` only, so the whole table costs
/// one pass per `m` and no scratch beyond one column.
pub fn legendre_q_m(x: f64, lmax: usize, m: usize, out: &mut [f64]) {
    let mut prev = [0.0; L_MAX + 1];
    legendre_q(x, lmax, &mut prev);
    let rad = sqrt(x * x - 1.0);
    for k in 0..m {
        let mut cur = [0.0; L_MAX + 1];
        for l in (k + 1)..=lmax {
            cur[l] = (((l + k) as f64) * prev[l - 1] - ((l - k) as f64) * x * prev[l]) / rad;
        }
        prev = cur;
    }
    out[..=lmax].copy_from_slice(&prev[..=lmax]);
}

/// The `m`-th Fourier component of `1/r₁₂`, for any `m`.
///
/// ```text
/// K_m = (2/R) Σ_l c_m (2l + 1) [(l − m)!/(l + m)!]² P_l^m(λ_<) Q_l^m(λ_>) P_l^m(μ₁) P_l^m(μ₂),
/// ```
///
/// with `c₀ = 1` and `c_m = 2` for `m ≥ 1`. The `(−1)^m` that the complex form of the addition theorem carries is
/// *not* there once the two axes use the phase conventions above — the Fourier gate is the thing that says so.
///
/// `m = 2` is what a π–π density needs, because `cos²φ = ½ + ½cos 2φ`: that is the line that made `m ≤ 1`
/// insufficient, and it is now no longer a limit. The degree is clamped to `L_MAX` and the terms go like
/// `(λ_</λ_>)^l`, so a pair with `λ_</λ_>` near one is truncation-limited; the gate's geometries are chosen
/// where that truncation is at the last bits rather than where it is the answer.
pub fn neumann_m(lam1: f64, mu1: f64, lam2: f64, mu2: f64, r: f64, m: usize, lmax: usize) -> f64 {
    let (less, more, first_mu, second_mu) = if lam1 <= lam2 {
        (lam1, lam2, mu1, mu2)
    } else {
        (lam2, lam1, mu2, mu1)
    };
    let degree = fmin(lmax as f64, L_MAX as f64) as usize;
    let mut p_less = [0.0; L_MAX + 1];
    let mut q_more = [0.0; L_MAX + 1];
    let mut p_first = [0.0; L_MAX + 1];
    let mut p_second = [0.0; L_MAX + 1];
    legendre_p_lambda_m(less, degree, m, &mut p_less);
    legendre_q_m(more, degree, m, &mut q_more);
    legendre_p_mu_m(first_mu, degree, m, &mut p_first);
    legendre_p_mu_m(second_mu, degree, m, &mut p_second);
    let mut total = 0.0;
    for l in m..=degree {
        // [(l − m)!/(l + m)!] = Π 1/j over j = l − m + 1 … l + m, which needs no factorial table
        let mut ratio = 1.0;
        for j in (l + 1 - m)..=(l + m) {
            ratio /= j as f64;
        }
        let mut coeff = (2 * l + 1) as f64 * ratio * ratio;
        if m > 0 {
            coeff *= 2.0;
        }
        total += coeff * p_less[l] * q_more[l] * p_first[l] * p_second[l];
    }
    2.0 * total / r
}

/// The same component read off the exact distance by a φ quadrature: knows no Legendre function at all.
///
/// This is the only independent statement of what `neumann_m` is. `m = 0` is the average over Δφ, and `m ≥ 1` is
/// `(1/π)∫ dΔφ cos(mΔφ)/r₁₂`, the coefficient of `cos(mΔφ)` in the Fourier series of the distance.
pub fn angle_average_m(
    lam1: f64,
    mu1: f64,
    lam2: f64,
    mu2: f64,
    r: f64,
    m: usize,
    samples: usize,
) -> f64 {
    let h = 0.5 * r;
    let z1 = h * lam1 * mu1;
    let z2 = h * lam2 * mu2;
    let rho1 = h * sqrt((lam1 * lam1 - 1.0) * (1.0 - mu1 * mu1));
    let rho2 = h * sqrt((lam2 * lam2 - 1.0) * (1.0 - mu2 * mu2));
    let mut total = 0.0;
    for k in 0..samples {
        let phi = 2.0 * PI * (k as f64 + 0.5) / samples as f64;
        let (sin_phi, cos_phi) = helicity_dmath::sin_cos(phi);
        let dx = rho1 - rho2 * cos_phi;
        let dy = rho2 * sin_phi;
        let dz = z1 - z2;
        let weight = if m == 0 {
            1.0
        } else {
            2.0 * helicity_dmath::cos(m as f64 * phi)
        };
        total += weight / sqrt(dx * dx + dy * dy + dz * dz);
    }
    total / samples as f64
}

#[cfg(test)]
mod tests;
