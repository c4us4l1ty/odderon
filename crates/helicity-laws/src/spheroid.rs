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

use helicity_dmath::{cos, exp, fabs, fmax, fmin, ln, sqrt, PI};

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

/// `x^n` by repeated multiplication. Exact for the small powers used here, and free of the host `powf`.
fn ipow(x: f64, n: u32) -> f64 {
    let mut acc = 1.0;
    for _ in 0..n {
        acc *= x;
    }
    acc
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
mod tests {
    extern crate std;

    use super::*;

    /// One-centre integrals have closed forms that do not care where the other nucleus is, and they bracket every
    /// part of the axial machinery: the overlap sees `(z − z_C)²`, the attraction sees it once against `1/r`, and the
    /// kinetic sees it through both gradient parts. `T_pp/S_pp` is `ζ²/2` — the same value as for 1s, because the
    /// three gradient terms of a `2p_σ` cancel against each other exactly. That identity is the one a missing `ẑ`
    /// term or a mispaired `(z − z_C)/r` shows up in.
    #[test]
    fn the_axial_function_identities_hold() {
        let zeta = 1.3;
        let spheroid = Spheroid::new(1.4, zeta, DEFAULT);
        let s = Slater::new(0, zeta);
        let p = Slater::axial(0, zeta, 1);

        let s_ss = spheroid.overlap(s, s);
        let s_pp = spheroid.overlap(p, p);
        let s_sp = spheroid.overlap(s, p);
        let exact_ss = PI / (zeta * zeta * zeta);
        let exact_pp = PI / (zeta * zeta * zeta * zeta * zeta);
        assert!(
            fabs(s_ss - exact_ss) / exact_ss < 1e-9,
            "S_ss {} vs {}",
            s_ss,
            exact_ss
        );
        assert!(
            fabs(s_pp - exact_pp) / exact_pp < 1e-9,
            "S_pp {} vs {}",
            s_pp,
            exact_pp
        );
        // s and p on one centre are orthogonal by parity about that centre, and no quadrature has to know it
        assert!(fabs(s_sp) < 1e-9, "S_sp {}", s_sp);

        let half_zeta_squared = 0.5 * zeta * zeta;
        let t_ss_ratio = spheroid.kinetic(s, s) / s_ss;
        let t_pp_ratio = spheroid.kinetic(p, p) / s_pp;
        assert!(
            fabs(t_ss_ratio - half_zeta_squared) < 1e-9,
            "T_ss/S_ss {} vs ζ²/2 {}",
            t_ss_ratio,
            half_zeta_squared
        );
        assert!(
            fabs(t_pp_ratio - half_zeta_squared) < 1e-9,
            "T_pp/S_pp {} vs ζ²/2 {} — the three gradient terms must cancel",
            t_pp_ratio,
            half_zeta_squared
        );
        // the attraction of the function to its *own* nucleus: adding the second one is a different integral,
        // −ζ − ⟨χ|1/r_B|χ⟩, and comparing that sum with −ζ would look like a factor-of-two failure
        let v_ss = spheroid.attraction(s, s, 0);
        let v_pp = spheroid.attraction(p, p, 0);
        assert!(
            fabs(v_ss / s_ss + zeta) < 1e-9,
            "V_ss/S_ss {} vs −ζ {}",
            v_ss / s_ss,
            -zeta
        );
        // the axial function sits further from its nucleus on average, and pays exactly half
        assert!(
            fabs(v_pp / s_pp + 0.5 * zeta) < 1e-9,
            "V_pp/S_pp {} vs −ζ/2 {}",
            v_pp / s_pp,
            -0.5 * zeta
        );
    }

    /// The `m`-th component of `1/r₁₂`, against the φ-Fourier coefficient of the exact distance. This is the gate
    /// for the whole `m ≠ 0` machinery at once: the λ-side continuation of `P_l^1`, the μ-side Condon–Shortley sign,
    /// `Q_l^1` from the derivative identity, and whether the coefficient carries a `(−1)^m`. It does not.
    #[test]
    fn the_m_component_kernel_is_the_fourier_coefficient_of_the_distance() {
        let r = 1.4;
        // The series is truncated at L_MAX = 24, so the cases are chosen where that is converged: the terms go
        // like (λ_</λ_>)^l and (1.08/2.6)^24 is 1e−10. A pair like λ = 1.7 against 2.4 needs far more than twenty
        // four terms and looks like a kernel error when it is only truncation.
        let cases = [
            (1.02, 0.35, 2.4, -0.55),
            (1.10, 0.70, 3.0, 0.10),
            (1.08, 0.20, 2.6, -0.30),
        ];
        // The oracle is a midpoint rule, and its own error at m = 3 is 5e−13 — two orders inside the gate, so
        // the gate is measuring the kernel rather than the quadrature it is compared against.
        for &(lam1, mu1, lam2, mu2) in &cases {
            for m in [0usize, 1, 2, 3] {
                let series = neumann_m(lam1, mu1, lam2, mu2, r, m, 40);
                let exact = angle_average_m(lam1, mu1, lam2, mu2, r, m, 512);
                assert!(
                    fabs(series - exact) < 1e-7 * fabs(exact) + 1e-13,
                    "m = {} at ({}, {} | {}, {}): series {} vs fourier {}",
                    m,
                    lam1,
                    mu1,
                    lam2,
                    mu2,
                    series,
                    exact
                );
            }
            // and the m = 0 branch is the kernel the s-only code already used, to the bit
            let both = neumann_m(lam1, mu1, lam2, mu2, r, 0, 40);
            let known = neumann(lam1, mu1, lam2, mu2, r, 40);
            assert!(fabs(both - known) < 1e-14, "{} vs {}", both, known);
        }
    }

    /// A π function `x exp(−ζr)` on one centre has closed forms for everything, because `⟨x² f(r)⟩ = ⅓⟨r² f(r)⟩`
    /// and the radial moments are `∫ r^n e^{−αr} dr = n!/α^{n+1}` with `α = 2ζ`:
    ///
    /// ```text
    /// S = π/ζ⁵,        T/S = ζ²/2,        ⟨1/r_A⟩/S = −ζ/2
    /// ```
    ///
    /// Those three are the whole of the π one-electron machinery: `S` catches the transverse factor and the volume
    /// element, `T/S` catches the gradient — including the sign of the `x̂·r̂` cross term, which flips the answer
    /// from `ζ²/2` to `ζ² − ζ` if it is dropped — and `V/S` catches the attraction. The third closed form is also
    /// the one that distinguishes a π function from a σ one: `⟨1/r⟩/S` is `−ζ` for 1s and `−ζ/2` for π.
    #[test]
    fn the_pi_one_electron_integrals_have_closed_forms() {
        let zeta = 1.19;
        let spheroid = Spheroid::new(1.4, zeta, DEFAULT);
        let pi_x = Slater::pi(0, zeta, 1);
        let pi_y = Slater::pi(0, zeta, 2);

        let s = spheroid.overlap(pi_x, pi_x);
        let closed = PI / (zeta * zeta * zeta * zeta * zeta);
        assert!(fabs(s - closed) < 1e-10 * closed, "S = {} vs {}", s, closed);

        let t = spheroid.kinetic(pi_x, pi_x);
        assert!(
            fabs(t / s - 0.5 * zeta * zeta) < 1e-9,
            "T/S = {} vs {}",
            t / s,
            0.5 * zeta * zeta
        );

        let v = spheroid.attraction(pi_x, pi_x, 0);
        assert!(
            fabs(v / s + 0.5 * zeta) < 1e-9,
            "V/S = {} vs {}",
            v / s,
            -0.5 * zeta
        );

        // x and y are the same integral, and y's attraction to *its* nucleus is the same as x's
        assert!(
            fabs(s - spheroid.overlap(pi_y, pi_y)) < 1e-14,
            "x/y overlap differ"
        );
        assert!(
            fabs(t - spheroid.kinetic(pi_y, pi_y)) < 1e-14,
            "x/y kinetic differ"
        );
        assert!(
            fabs(v - spheroid.attraction(pi_y, pi_y, 0)) < 1e-14,
            "x/y attraction differ"
        );
    }

    /// The π block does not mix with the σ block, and it splits into `x` and `y` blocks that are identical. Both
    /// statements are exact by symmetry, so they are tested as zeros rather than as small numbers: a stray `φ`
    /// factor that survived an integral would show up here as a nonzero σ–π element.
    #[test]
    fn the_pi_block_is_orthogonal_to_sigma_and_twofold_degenerate() {
        let zeta = 1.19;
        let spheroid = Spheroid::new(1.4, zeta, DEFAULT);
        let s_a = Slater::new(0, zeta);
        let p_a = Slater::axial(0, zeta, 1);
        let pi_xa = Slater::pi(0, zeta, 1);
        let pi_ya = Slater::pi(0, zeta, 2);
        let pi_xb = Slater::pi(1, zeta, 1);

        assert_eq!(spheroid.overlap(s_a, pi_xa), 0.0, "σ–π_x overlap");
        assert_eq!(spheroid.overlap(p_a, pi_xa), 0.0, "p_σ–π_x overlap");
        assert_eq!(spheroid.overlap(pi_xa, pi_ya), 0.0, "π_x–π_y overlap");
        assert_eq!(spheroid.kinetic(s_a, pi_xa), 0.0, "σ–π_x kinetic");
        assert_eq!(spheroid.attraction(s_a, pi_xa, 0), 0.0, "σ–π_x attraction");
        assert_eq!(
            spheroid.attraction(pi_xa, pi_ya, 1),
            0.0,
            "π_x–π_y attraction"
        );

        // The one-electron π Hamiltonian in {π_xA, π_xB}: the σ_g orbital is below both, and the two combinations
        // are the π_g (bonding, lower) and π_u (antibonding, higher) orbitals.
        let h_aa = spheroid.kinetic(pi_xa, pi_xa)
            + spheroid.attraction(pi_xa, pi_xa, 0)
            + spheroid.attraction(pi_xa, pi_xa, 1);
        let h_bb = spheroid.kinetic(pi_xb, pi_xb)
            + spheroid.attraction(pi_xb, pi_xb, 0)
            + spheroid.attraction(pi_xb, pi_xb, 1);
        let h_ab = spheroid.kinetic(pi_xa, pi_xb)
            + spheroid.attraction(pi_xa, pi_xb, 0)
            + spheroid.attraction(pi_xa, pi_xb, 1);
        let s_ab = spheroid.overlap(pi_xa, pi_xb);
        assert!(
            fabs(h_aa - h_bb) < 1e-12,
            "the two centres differ: {} vs {}",
            h_aa,
            h_bb
        );
        assert!(
            s_ab > 0.0 && h_ab < 0.0,
            "the π overlap and hopping must be bonding: {} {}",
            s_ab,
            h_ab
        );

        // The two combinations, divided through by `S_aa` first. The overlaps here are of *unnormalised* Slater
        // functions, so `S_ab` is 1.016 — greater than one — while the normalised overlap is 0.772. Using the
        // unnormalised `S_ab` in `(H_aa ∓ H_ab)/(1 ∓ S_ab)` gives a McDonald's-sign denominator and a π_u of
        // −3.7 Ha; that arithmetic error is the one this test first made.
        let s_aa = spheroid.overlap(pi_xa, pi_xa);
        let s_norm = s_ab / s_aa;
        let sym = (h_aa + h_ab) / (s_aa * (1.0 + s_norm));
        let asym = (h_aa - h_ab) / (s_aa * (1.0 - s_norm));
        assert!(
            s_norm < 1.0,
            "the π overlap must be a proper overlap: {}",
            s_norm
        );
        assert!(sym < asym, "π_g {} is not below π_u {}", sym, asym);
        // and the π_g must sit above the σ_g: a π orbital has no density on the axis to bind with
        let s_s = spheroid.overlap(s_a, s_a);
        let h_ss = spheroid.kinetic(s_a, s_a)
            + spheroid.attraction(s_a, s_a, 0)
            + spheroid.attraction(s_a, s_a, 1);
        assert!(sym > h_ss / s_s, "π_g {} below σ_g {}", sym, h_ss / s_s);
    }

    /// The m-summed kernel has to leave the σ numbers where they were. Its coefficient at `m = 0` is
    /// `A_0(σσ)² = 4π²`, the constant the old code carried, so this is the gate that says the generalisation did not
    /// move the ladder — these four numbers are what the H₂ energies of B3.5–B3.9 are built from.
    #[test]
    fn the_m_summed_eri_leaves_the_sigma_numbers_where_they_were() {
        let zeta = 1.19;
        let spheroid = Spheroid::new(1.4, zeta, DEFAULT);
        let a = Slater::new(0, zeta);
        let b = Slater::new(1, zeta);
        let rows = [
            ("(aa|aa)", (a, a, a, a), 2.584_907_407_460_553),
            ("(aa|ab)", (a, a, a, b), 1.537_889_364_087),
            ("(aa|bb)", (a, a, b, b), 1.937_740_470_429),
            ("(ab|ab)", (a, b, a, b), 1.057_056_588_461),
        ];
        for (name, (i, j, k, l), anchor) in rows {
            let value = spheroid.eri(i, j, k, l);
            assert!(
                fabs(value - anchor) / anchor < 1e-9,
                "{} moved: {} vs {}",
                name,
                value,
                anchor
            );
        }
    }

    /// The one-centre π Coulomb integrals, against a route that shares nothing with this file.
    ///
    /// Expand both densities about the common centre and use `1/r₁₂ = Σ_l r_<^l r_>^{−l−1} P_l(cos γ)`. A density
    /// `x e^{−2ζr}` then interacts only through the angular projections of its factor onto `P_l(μ)` and
    /// `P_l^m(μ)cos(mφ)`, and the whole angular content is three numbers: `l = 1` gives `16π²/9` for two
    /// `x e^{−2ζr}` factors, and `l = 2` gives `64π²/225` for two `x²` densities and `−32π²/225` for `x²` against
    /// `y²`. Those are hand derivations from the addition theorem in its `P_l` form, checked against a quadrature in
    /// the prototype rather than here. The radial factors are 2-D quadratures split at `r₁ = r₂`, and the oracle
    /// first reproduces the one-centre σ element from `π²·5/(8ζ⁵)` to 1e−10 — which is what makes it usable as the
    /// other side of a comparison.
    ///
    /// Each row exercises a different `m`, and there are only three: `m = 0` alone for `(π_x π_x|σσ)`, `m = 1`
    /// alone for `(π_x σ|π_x σ)` — whose `A_0` is zero — and `(π_x π_x|π_x π_x)` for `m = 0` and `m = 2` together.
    /// `(π_x π_y|π_x π_y)` is the only row that is nonzero through the *sine* half of the addition theorem alone.
    ///
    /// The gate is 2e−5 rather than 1e−12 because the quadrature, not the formula, is the limit here: the σ element
    /// on this geometry is already 8e−8 off, and the rest is the `m = 2` kernel's own resolution in λ.
    #[test]
    fn the_one_centre_pi_coulomb_integrals_are_the_channel_sum() {
        let zeta = 1.19;
        let spheroid = Spheroid::new(1.4, zeta, DEFAULT);
        let sigma = Slater::new(0, zeta);
        let pi_x = Slater::pi(0, zeta, 1);
        let pi_y = Slater::pi(0, zeta, 2);
        let rows = [
            ((pi_x, pi_x, pi_x, pi_x), 0.807_244_043_4),
            ((pi_x, pi_x, pi_y, pi_y), 0.720_235_703_4),
            ((pi_x, pi_y, pi_x, pi_y), 0.043_504_170_0),
            ((pi_x, pi_x, sigma, sigma), 1.277_759_365_9),
            ((sigma, sigma, pi_x, pi_x), 1.277_759_365_9),
            ((pi_x, sigma, pi_x, sigma), 0.212_959_894_3),
            // the same integral through the sine half: `σ·π_y` has no cosine content at all
            ((pi_y, sigma, pi_y, sigma), 0.212_959_894_3),
        ];
        for ((i, j, k, l), anchor) in rows {
            let value = spheroid.eri(i, j, k, l);
            assert!(
                fabs(value - anchor) / anchor < 2e-5,
                "one-centre π Coulomb: {} vs {}",
                value,
                anchor
            );
        }
        // Orthogonal by symmetry, and exactly so: every azimuthal coefficient of an `x·y` pair against an `x·x`
        // pair vanishes, in both halves of the table.
        assert_eq!(spheroid.eri(pi_x, pi_x, pi_x, pi_y), 0.0);
        assert_eq!(spheroid.eri(pi_x, sigma, pi_y, sigma), 0.0);
        // `y` is `x` after a quarter turn, which is a symmetry of the molecule and one of the integral too
        let cube = spheroid.eri(pi_x, pi_x, pi_x, pi_x);
        let turned = spheroid.eri(pi_y, pi_y, pi_y, pi_y);
        assert!(fabs(turned - cube) < 1e-12, "x vs y: {} {}", turned, cube);
        // A σ–π pair has no m = 0 content at all, so the whole of `(π_x σ|π_x σ)` is the m = 1 kernel: if the sum
        // over m were wired to m = 0 only, this would be exactly zero rather than a fifth of a hartree.
        assert_eq!(azimuthal_cos(pi_x.w, sigma.w, 0), 0.0);
        // The coefficient is `A_1² = π²`, so the kernel itself is a fortieth of the integral.
        assert!(fabs(spheroid.kernel(pi_x, sigma, pi_x, sigma, 1)) > 1e-3);
    }

    /// The symmetries the m-summed integral has to keep: the two functions of a pair enter only through their
    /// product, the two electrons are interchangeable, and the molecule's quarter turn holds. `COARSE` because the
    /// statements are identities of the arithmetic rather than approximations to a quadrature limit.
    #[test]
    fn the_m_summed_eri_respects_its_symmetries() {
        let zeta = 1.19;
        let spheroid = Spheroid::new(1.4, zeta, COARSE);
        let sigma_a = Slater::new(0, zeta);
        let sigma_b = Slater::new(1, zeta);
        let pi_xa = Slater::pi(0, zeta, 1);
        let pi_ya = Slater::pi(0, zeta, 2);
        let pi_xb = Slater::pi(1, zeta, 1);
        let pi_yb = Slater::pi(1, zeta, 2);

        // A π–σ pair has no m = 0 content, so this number is entirely the m = 1 term, on two centres
        let direct = spheroid.eri(pi_xa, sigma_a, pi_xb, sigma_b);
        assert!(fabs(direct) > 1e-3, "π σ vanished: {}", direct);
        let pair = spheroid.eri(sigma_a, pi_xa, pi_xb, sigma_b) - direct;
        assert!(fabs(pair) < 1e-12, "pair swap: {}", pair);
        let electrons = spheroid.eri(pi_xb, sigma_b, pi_xa, sigma_a) - direct;
        assert!(fabs(electrons) < 1e-12, "electron swap: {}", electrons);
        let turned = spheroid.eri(pi_ya, sigma_a, pi_yb, sigma_b) - direct;
        assert!(fabs(turned) < 1e-12, "x against y: {}", turned);
        // The mixed π pair is the sine half of the table on both sides, so it is the only element here that can
        // see that half at all — and it is not zero.
        let mixed = spheroid.eri(pi_xa, pi_ya, pi_xb, pi_yb);
        assert!(fabs(mixed) > 1e-6, "mixed pair: {}", mixed);
        let reflected = spheroid.eri(pi_ya, pi_xa, pi_yb, pi_xb) - mixed;
        assert!(fabs(reflected) < 1e-12, "π_x π_y: {}", reflected);
    }

    #[test]
    fn the_gauss_rule_is_exact_to_its_degree() {
        let mut x = [0.0; N_MAX];
        let mut w = [0.0; N_MAX];
        for n in [8usize, 24, 64] {
            gauss_legendre(n, -1.0, 1.0, &mut x, &mut w);
            let sum: f64 = w.iter().take(n).sum();
            assert!(fabs(sum - 2.0) < 1e-14, "weights sum to {}", sum);
            // ∫ x^(2n-2) dx = 2/(2n-1)
            let mut moment = 0.0;
            for i in 0..n {
                let mut power = 1.0;
                for _ in 0..(2 * n - 2) {
                    power *= x[i];
                }
                moment += w[i] * power;
            }
            let exact = 2.0 / (2.0 * n as f64 - 1.0);
            assert!(
                fabs(moment - exact) / exact < 1e-12,
                "top moment {} vs {}",
                moment,
                exact
            );
        }
    }

    #[test]
    fn q_l_matches_its_integral_representation() {
        // Q_l(x) = ∫₀^∞ (x + √(x²−1) cosh t)^(−l−1) dt, which knows nothing about any recurrence.
        let x = 2.9;
        let mut q = [0.0; N_MAX];
        legendre_q(x, 30, &mut q);
        let a = sqrt(x * x - 1.0);
        let mut t = [0.0; N_MAX];
        let mut w = [0.0; N_MAX];
        // to t = 22: the integrand is e^(−22) there for l = 0, and beyond it `amplitude^(l+1)` overflows for l = 30
        gauss_legendre(48, 0.0, 22.0, &mut t, &mut w);
        for l in [0usize, 5, 20, 30] {
            let mut reference = 0.0;
            for i in 0..48 {
                let amplitude = x + a * helicity_dmath::cosh(t[i]);
                reference += w[i] / helicity_dmath::pow(amplitude, l as f64 + 1.0);
            }
            // 1e−7, not 1e−12: at high degree the reference is the less accurate side, being 48 nodes against an
            // integrand that is `amplitude^(−l−1)` and consequently very sharp. Miller's side is exact.
            assert!(
                fabs(q[l] - reference) / fabs(reference) < 1e-7,
                "Q_{} {} vs {}",
                l,
                q[l],
                reference
            );
        }
    }

    #[test]
    fn the_kernel_is_the_angle_average() {
        // The m = 0 part of the addition theorem is the φ-average of 1/r₁₂, and nothing else is.
        let r = 1.4;
        // The series converges like (λ_</λ_>)^l, so the pairs are chosen with that ratio well below one:
        // at equal λ it converges only conditionally, which is why a point on the diagonal is *not* a test.
        for &(l1, m1, l2, m2) in &[
            (1.05, 0.2, 4.0, 0.7),
            (1.1, -0.3, 4.5, 0.5),
            (2.0, 0.4, 7.0, -0.6),
        ] {
            let series = neumann(l1, m1, l2, m2, r, L_MAX);
            let average = angle_average(l1, m1, l2, m2, r, 4000);
            assert!(
                fabs(series - average) / average < 1e-9,
                "series {} vs average {} at ({}, {}, {}, {})",
                series,
                average,
                l1,
                m1,
                l2,
                m2
            );
        }
    }

    #[test]
    fn the_overlap_is_the_analytic_two_centre_integral() {
        // ⟨exp(−ζr_A)|exp(−ζr_B)⟩ = (π/ζ³) e^(−ζR)(1 + ζR + (ζR)²/3), equal exponents and unnormalised:
        // the normalisation π/ζ³ is the one-centre overlap ⟨χ|χ⟩, which the next test pins separately.
        for &(r, z) in &[(1.4, 1.0), (1.4, 1.2), (2.0, 0.8), (3.2, 1.2)] {
            let spheroid = Spheroid::new(r, z, DEFAULT);
            let a = Slater::new(0, z);
            let b = Slater::new(1, z);
            let numeric = spheroid.overlap(a, b);
            let exact = PI * exp(-z * r) * (1.0 + z * r + z * z * r * r / 3.0)
                / helicity_dmath::pow(z, 3.0);
            // 1e−9 rather than 1e−12: the λ rule is what limits the one-electron integrals, while the identity
            // itself is exact. The two-electron values below are the tight gates.
            assert!(
                fabs(numeric - exact) / exact < 1e-9,
                "overlap {} vs {} at R = {}, ζ = {}",
                numeric,
                exact,
                r,
                z
            );
        }
    }

    #[test]
    fn the_same_centre_elements_are_the_slater_identities() {
        // ⟨χ|T|χ⟩/⟨χ|χ⟩ = ζ²/2 and ⟨χ|1/r|χ⟩/⟨χ|χ⟩ = ζ, both exact for an unnormalised 1s.
        let z = 1.37;
        let spheroid = Spheroid::new(1.4, z, DEFAULT);
        let a = Slater::new(0, z);
        let s = spheroid.overlap(a, a);
        let norm = PI / helicity_dmath::pow(z, 3.0);
        assert!(
            fabs(s - norm) / norm < 1e-9,
            "self overlap {} vs {}",
            s,
            norm
        );
        assert!(
            fabs(spheroid.kinetic(a, a) / s - z * z / 2.0) < 1e-9,
            "kinetic ratio"
        );
        assert!(
            fabs(spheroid.attraction(a, a, 0) / s + z) < 1e-9,
            "own-centre attraction"
        );
    }

    #[test]
    fn the_one_centre_coulomb_integral_is_the_closed_form() {
        // (χχ|χχ) for χ = exp(−ζr) is π²·5/(8ζ⁵); putting all four indices on one centre tests the kernel at zero
        // separation between the charge clouds, which is the hardest case for a two-centre expansion.
        let z = 1.0;
        let spheroid = Spheroid::new(1.4, z, MEDIUM);
        let a = Slater::new(0, z);
        let numeric = spheroid.eri(a, a, a, a);
        let exact = PI * PI * 5.0 / (8.0 * helicity_dmath::pow(z, 5.0));
        assert!(
            fabs(numeric - exact) / exact < 5e-3,
            "one-centre coulomb {} vs {}",
            numeric,
            exact
        );
    }

    #[test]
    fn the_two_centre_coulomb_integral_is_the_closed_form() {
        // For equal exponents, (aa|bb) = π² J(ζR)/ζ⁵ with J(z) = (1/z)[1 − e^(−2z)(1 + 11z/8 + 3z²/4 + z³/6)].
        // This one is independent of everything in this file: it is the textbook two-centre integral.
        for &(r, z) in &[(1.4, 1.0), (1.4, 1.2), (2.0, 1.0)] {
            let spheroid = Spheroid::new(r, z, DEFAULT);
            let a = Slater::new(0, z);
            let b = Slater::new(1, z);
            let numeric = spheroid.eri(a, a, b, b);
            let x = z * r;
            let j = (1.0
                - exp(-2.0 * x) * (1.0 + 11.0 * x / 8.0 + 3.0 * x * x / 4.0 + x * x * x / 6.0))
                / x;
            let exact = PI * PI * j / helicity_dmath::pow(z, 5.0);
            assert!(
                fabs(numeric - exact) / exact < 1e-6,
                "coulomb {} vs {} at R = {}, ζ = {}",
                numeric,
                exact,
                r,
                z
            );
        }
    }

    #[test]
    fn the_mirror_integrals_agree() {
        // equal exponents make (bb|bb) = (aa|aa) and (ab|bb) = (aa|ab); the energy relies on it.
        let z = 1.2;
        let spheroid = Spheroid::new(1.4, z, COARSE);
        let a = Slater::new(0, z);
        let b = Slater::new(1, z);
        // relative, and only to the quadrature's own accuracy: the two are equal by symmetry of the molecule,
        // not term by term in the rule, so the coarse order cannot do better than its budget.
        let i_aaaa = spheroid.eri(a, a, a, a);
        let i_aaab = spheroid.eri(a, a, a, b);
        assert!(fabs(spheroid.eri(b, b, b, b) - i_aaaa) / i_aaaa < 1e-2);
        assert!(fabs(spheroid.eri(a, b, b, b) - i_aaab) / i_aaab < 1e-2);
    }
}
