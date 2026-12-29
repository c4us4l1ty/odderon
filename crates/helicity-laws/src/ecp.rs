//! Effective core potentials: the def2 ECP60MDF for gold, and the matrix elements it induces between Gaussian
//! primitives.
//!
//! An ECP replaces the sixty core electrons of gold ([`AU_DEF2`]'s `core_electrons`) with a potential acting only
//! on the valence space:
//!
//! ```text
//! V_ECP(r) = V_loc(r) + Σ_{l=0}^{2} ΔV_l(r) P_l
//! ```
//!
//! `V_loc` and each `ΔV_l` are sums of `r`² Gaussians, `Σ_i c_i exp(−β_i r²)`, about the nucleus they belong to,
//! with `r` measured from that nucleus; `P_l` is the projector onto angular momentum `l` about the same centre.
//! The BSE `def2-ECP` table stores the channels already differenced (`ΔV_l = V_l − V_loc`, which is why the
//! `l = 0, 1, 2` coefficient lists end in the negated local coefficients), and this module keeps them in that form:
//! the caller adds [`Ecp::au_def2`]'s local part once and each channel once, and supplies the *reduced* nuclear
//! charge `Z − core` wherever a nucleus of this element appears — PySCF's convention, measured: with an ECP
//! present its `atom_charges()` returns 19 for gold, and its nuclear repulsion and attraction both use 19.
//!
//! ## The projector matrix element, and a normalisation that has to be stated
//!
//! `⟨a|e^{−βr²} P_l|b⟩` for primitives `a`, `b` is computed two ways. When either primitive sits *on* the ECP
//! centre, `P_l` acts on that primitive's monomial alone — a finite harmonic projection (the traceless part of a
//! homogeneous polynomial, extracted by the descending Laplacian recursion in [`harm_component`]) — and the rest
//! is a three-Gaussian moment. When both primitives sit off the centre, each is expanded about the centre in a
//! harmonic (T-)series, `φ^{(l)}(u) = N e^{−αd²} e^{−αu²} Σ_k r^{2k} H_l^k(u)` with `u = r − C`, `d` the primitive's
//! displacement from `C`, and `H_l^k` harmonic homogeneous pieces of degree `l` obtained from the recurrence
//! `S_{k+1} = (∇ + 2αd)² S_k` on the displaced monomial (see [`harmonic_series`]); the element is then
//! `Σ_{k,k'} M_{kk'} ⟨H_l^{a,k}, H_l^{b,k'}⟩_{sphere}` with closed-form radial moments `M_{kk'}`. Both primitives
//! are expanded, so no moment with a degree-growing polynomial is ever formed — the form a lattice sum over ECP
//! images can afford. Pairs whose Cauchy–Schwarz bound `√⟨a²e^{−βr²}⟩ √⟨b²e^{−βr²}⟩` falls below [`SERIES_SKIP`]
//! never reach the series.
//!
//! One further factor is empirical and load-bearing — but it belongs to the *comparison* convention, not to
//! this kernel. Libcint (hence PySCF) normalises a primitive monomial `w` with `g(w)` times this crate's
//! [`Primitive::norm`], where `g²` takes the seven values in [`factor2`]: 1 for `s` and `p`, `4π/5` and `4π/15`
//! for the two shapes of `d`, `4π/7`, `4π/35`, `4π/105` for the three shapes of `f` — measured three ways: in
//! PySCF's overlap diagonals (a contracted `xx` function's self-overlap is `4π/5`, not 1), in its `int1e_ecp`
//! elements against custom-ECP probes (every channel, local included, off by exactly `g(w_a) g(w_b)`, independent
//! of `l`, of both exponents and of `β`), and in the full-AuH gate below. Its basis functions are therefore
//! `g(w)` times this crate's unit-normalised ones, and every element it reports carries that factor relative to
//! ours. The kernel below computes the operator in *this crate's* normalisation — no `g` — and [`factor`] exists
//! so a comparison against a libcint-based code can translate. (An earlier draft applied the factor here,
//! matching PySCF's ECP elements while this crate's overlap, kinetic and nuclear stayed unscaled: a mixed
//! convention, wrong by `4π/5` on every `d` ECP element. The factor is a basis convention, not part of the
//! operator.) Primitives of degree above three are refused by [`factor2`], because no measurement has been made
//! there.

use alloc::vec::Vec;

use helicity_dmath::{exp, fabs, sqrt, PI};

use crate::gaussian::Primitive;

/// The widest Gaussian list an ECP channel here holds. def2's gold channels use at most four terms.
pub const MAX_TERMS: usize = 4;

/// How many semilocal channels [`Ecp`] carries: `l = 0, 1, 2`. A channel's terms are the *difference* potential
/// `V_l − V_loc` already, per the module docs.
pub const CHANNELS: usize = 3;

/// A primitive pair's projector contribution below this Cauchy–Schwarz bound is returned as zero rather than
/// summed by the T-series. The bound is exact (`P_l` is a projector, so `|P_l| ≤ 1` in operator norm against the
/// `e^{−βr²}` weight), so the truncation error per element is at most the bound times the term coefficient it
/// multiplies — measured in the tests at `1e-11` per pair, against matrix elements of order `1e2`.
const SERIES_SKIP: f64 = 1e-12;

/// One radial channel of an ECP: `Σ_i c_i exp(−β_i r²)` as `(β_i, c_i)` pairs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Channel {
    /// The `(exponent, coefficient)` terms, in file order.
    pub terms: [(f64, f64); MAX_TERMS],
    /// How many of `terms` are live.
    pub count: usize,
}

impl Channel {
    const fn new(terms: [(f64, f64); MAX_TERMS], count: usize) -> Self {
        Channel { terms, count }
    }
}

/// A scalar-relativistic effective core potential: a local part and [`CHANNELS`] semilocal difference channels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ecp {
    /// Electrons removed from the valence count — gold's sixty in [`AU_DEF2`]. The reduced nuclear charge a
    /// caller must use in place of `Z` is `Z − core_electrons` (as an `f64` subtraction at the call site).
    pub core_electrons: u32,
    /// `V_loc`: the multiplication operator `Σ_i c_i exp(−β_i r²)`.
    pub local: Channel,
    /// `ΔV_l = V_l − V_loc` for `l = 0, 1, 2`, each multiplying its projector `P_l`.
    pub semilocal: [Channel; CHANNELS],
}

/// def2-ECP60MDF for gold (`Z = 79`, sixty core electrons), BSE `ahlrichs/def2-ECP.1.json`, reference
/// Andrae *et al.* (1990). All terms are `r`² Gaussians; the semilocal lists are `V_l − V_loc` as stored.
pub const AU_DEF2: Ecp = Ecp {
    core_electrons: 60,
    local: Channel::new(
        [
            (4.78982, 30.490_088_9),
            (2.39491, 5.171_073_81),
            (0.0, 0.0),
            (0.0, 0.0),
        ],
        2,
    ),
    semilocal: [
        Channel::new(
            [
                (13.2051, 426.846_679_2),
                (6.60255, 37.007_082_85),
                (4.78982, -30.490_088_9),
                (2.39491, -5.171_073_81),
            ],
            4,
        ),
        Channel::new(
            [
                (10.45202, 261.199_580_38),
                (5.22601, 26.962_496_04),
                (4.78982, -30.490_088_9),
                (2.39491, -5.171_073_81),
            ],
            4,
        ),
        Channel::new(
            [
                (7.8511, 124.790_665_61),
                (3.92555, 16.300_725_73),
                (4.78982, -30.490_088_9),
                (2.39491, -5.171_073_81),
            ],
            4,
        ),
    ],
};

impl Ecp {
    /// The def2 gold potential, [`AU_DEF2`].
    pub const fn au_def2() -> Self {
        AU_DEF2
    }

    /// The nuclear charge an ECP-carrying nucleus presents to every integral: `z` less the core count.
    pub fn reduced_charge(&self, z: f64) -> f64 {
        z - self.core_electrons as f64
    }
}

/// The squared ratio of libcint's primitive normalisation to this crate's, for one monomial `w = (i, j, k)`;
/// see the module docs. A libcint-based code's matrix element between two functions of shapes `w_a`, `w_b` is
/// this crate's element times `sqrt(factor2(w_a) · factor2(w_b))`.
///
/// Keyed by the sorted powers, so axis permutations agree — the kernel is rotationally symmetric in its axes.
///
/// # Panics
///
/// If the monomial's total degree exceeds three: the table above is measured to `f`, and a `g` shell would be a
/// guess wearing a measurement's clothes.
pub fn factor2(i: u32, j: u32, k: u32) -> f64 {
    let mut e = [i, j, k];
    e.sort_unstable_by(|a, b| b.cmp(a));
    match (e[0], e[1], e[2]) {
        (0, 0, 0) | (1, 0, 0) => 1.0,
        (2, 0, 0) => 4.0 * PI / 5.0,
        (1, 1, 0) => 4.0 * PI / 15.0,
        (3, 0, 0) => 4.0 * PI / 7.0,
        (2, 1, 0) => 4.0 * PI / 35.0,
        (1, 1, 1) => 4.0 * PI / 105.0,
        _ => panic!(
            "no ECP factor measured for monomial powers ({i}, {j}, {k}); the table runs to degree three"
        ),
    }
}

/// [`factor2`]'s square root: the per-primitive multiplier a libcint-convention element carries relative to
/// this crate's. [`matrix_element`] itself does not apply it — see the module docs.
pub fn factor(i: u32, j: u32, k: u32) -> f64 {
    sqrt(factor2(i, j, k))
}

/// `⟨a|V_ECP|b⟩` for normalised primitives `a`, `b` and an ECP seated at `centre`, in this crate's primitive
/// normalisation.
///
/// The local part is a plain three-Gaussian moment; each semilocal channel multiplies its projector element
/// ([`projector_element`]). No libcint `g(w_a) g(w_b)` factor is applied — that ratio belongs to the other
/// convention, and [`factor`] translates to it; see the module docs.
pub fn matrix_element(a: &Primitive, b: &Primitive, ecp: &Ecp, centre: [f64; 3]) -> f64 {
    let mut total = 0.0;
    for t in 0..ecp.local.count {
        let (beta, coeff) = ecp.local.terms[t];
        total += coeff * plain_moment(a, b, centre, beta);
    }
    for l in 0..CHANNELS {
        let channel = &ecp.semilocal[l];
        // Both primitives off-centre, the harmonic series of each depends on `(primitive, centre, l)` only —
        // not on `beta` — so a channel's terms (four betas for gold) share one build, lazily: the
        // Cauchy–Schwarz bound is per-`beta` and most pairs in a lattice sum fail it for every beta, and
        // building series for those would cost more than the moments that reject them.
        let both_off = dist2(a.centre, centre) > 0.0 && dist2(b.centre, centre) > 0.0;
        let mut shared: Option<(HarmonicSeries, HarmonicSeries)> = None;
        for t in 0..channel.count {
            let (beta, coeff) = channel.terms[t];
            if both_off {
                if projector_bound(a, b, centre, beta) < SERIES_SKIP {
                    continue;
                }
                let series = shared.get_or_insert_with(|| {
                    (
                        harmonic_series(a, centre, l as u32),
                        harmonic_series(b, centre, l as u32),
                    )
                });
                total +=
                    coeff * projector_element_series(a, b, centre, beta, l as u32, Some(series));
            } else {
                total += coeff * projector_element(a, b, centre, beta, l as u32);
            }
        }
    }
    total
}

/// `∫ a(r) b(r) exp(−β|r−C|²) dr` for normalised primitives — the local term's kernel.
fn plain_moment(a: &Primitive, b: &Primitive, centre: [f64; 3], beta: f64) -> f64 {
    let pa = Poly::mono(a.i, a.j, a.k);
    let pb = Poly::mono(b.i, b.j, b.k);
    a.norm() * b.norm() * moment3(a.centre, a.alpha, &pa, b.centre, b.alpha, &pb, centre, beta)
}

/// `⟨a|exp(−β|r−C|²) P_l|b⟩` for normalised primitives, `P_l` the angular-momentum projector about `C`.
///
/// Dispatches on who sits on the centre: a primitive *at* `C` projects finitely (its monomial's traceless part);
/// a pair both off-centre goes through the T-series of [`harmonic_series`] after the [`SERIES_SKIP`] bound check.
/// The Cauchy–Schwarz bound of [`projector_element`]'s both-off-centre branch,
/// `√⟨a²e^{−βr²}⟩ √⟨b²e^{−βr²}⟩` — factored out so [`matrix_element`] can test it (and defer the series
/// build) without evaluating the element.
fn projector_bound(a: &Primitive, b: &Primitive, centre: [f64; 3], beta: f64) -> f64 {
    let pa = Poly::mono(a.i, a.j, a.k);
    let aa = moment3(a.centre, a.alpha, &pa, a.centre, a.alpha, &pa, centre, beta);
    let pb = Poly::mono(b.i, b.j, b.k);
    let bb = moment3(b.centre, b.alpha, &pb, b.centre, b.alpha, &pb, centre, beta);
    cauchy_bound(aa, bb).1
}

fn projector_element(a: &Primitive, b: &Primitive, centre: [f64; 3], beta: f64, l: u32) -> f64 {
    projector_element_series(a, b, centre, beta, l, None)
}

/// [`projector_element`] with the both-off-centre harmonic series supplied by the caller ([`matrix_element`]
/// shares one build across a channel's betas); `None` builds them here.
fn projector_element_series(
    a: &Primitive,
    b: &Primitive,
    centre: [f64; 3],
    beta: f64,
    l: u32,
    series: Option<&(HarmonicSeries, HarmonicSeries)>,
) -> f64 {
    let da = dist2(a.centre, centre);
    let db = dist2(b.centre, centre);
    let norms = a.norm() * b.norm();
    if da == 0.0 {
        let ha = harm_component(&Poly::mono(a.i, a.j, a.k), a.i + a.j + a.k, l);
        if ha.is_zero() {
            return 0.0;
        }
        let pb = Poly::mono(b.i, b.j, b.k);
        return norms * moment3(centre, a.alpha, &ha, b.centre, b.alpha, &pb, centre, beta);
    }
    if db == 0.0 {
        let hb = harm_component(&Poly::mono(b.i, b.j, b.k), b.i + b.j + b.k, l);
        if hb.is_zero() {
            return 0.0;
        }
        let pa = Poly::mono(a.i, a.j, a.k);
        return norms * moment3(a.centre, a.alpha, &pa, centre, b.alpha, &hb, centre, beta);
    }
    // Both off-centre: bound first, T-series second.
    if projector_bound(a, b, centre, beta) < SERIES_SKIP {
        return 0.0;
    }
    if let Some((ha, hb)) = series {
        return tseries_sum(a, b, ha, hb, centre, beta, l);
    }
    let ha = harmonic_series(a, centre, l);
    let hb = harmonic_series(b, centre, l);
    tseries_sum(a, b, &ha, &hb, centre, beta, l)
}

/// `sqrt(x)·sqrt(y)` with the nonnegativity the integral guarantees made explicit: a moment that comes back
/// negative by rounding at the `1e-18` level is floor noise, and its root is taken as zero rather than `NaN`.
fn cauchy_bound(x: f64, y: f64) -> (f64, f64) {
    let sx = if x > 0.0 { sqrt(x) } else { 0.0 };
    let sy = if y > 0.0 { sqrt(y) } else { 0.0 };
    (sx, sx * sy)
}

fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

/// One primitive's harmonic series about an ECP centre, reduced to the coefficients the sphere inner
/// product reads: one [`sphere_row`] per series term.
type HarmonicSeries = Vec<[f64; 6]>;

/// The harmonic pieces `H_l^k`, `k = 0, 1, ...`, of one displaced primitive about the ECP centre `C`, as
/// polynomials in `u = r − C`.
///
/// A primitive at `A = C + d` reads `φ(u) = N e^{−αd²} e^{−αu²} Q(u)` with `Q(u) = e^{2αu·d} P(u − d)`, `P` its
/// monomial. Its angular-momentum-`l` part about `C` is `N e^{−αd²} e^{−αu²} Σ_k r^{2k} H_l^k(u)` with `H_l^k`
/// harmonic and homogeneous of degree `l`. Writing `S_k` for the polynomials defined by `S_0 = P(u − d)` and
/// `S_{k+1} = (∇ + 2αd)² S_k = ΔS_k + 4α (d·∇)S_k + 4α²d² S_k` — so that `Δ^k Q = e^{2αu·d} S_k`, since `Δ` acting
/// on `e^{2αu·d} S` is `e^{2αu·d} (∇ + 2αd)² S` — the extraction of one homogeneous piece is finite:
///
/// ```text
/// H_l^k = Proj_l( [e^{2αu·d} S_k]_l ) / c_{k,l},   c_{k,l} = Π_{s=1}^{k} 2s(2l + 2s + 1),
/// ```
///
/// because `Δ^k` sends `r^{2k} H_l^k` to `c_{k,l} H_l^k` and annihilates every `r^{2j} H_l^j` with `j < k`, while
/// `Proj_l` discards the `j > k` pieces `Δ^k` leaves behind at lower angular momenta. `S_k` never exceeds the
/// monomial's degree (each term of the recurrence lowers or holds it), so the whole construction is small
/// polynomials throughout; convergence in `k` is factorial, from `c_{k,l}` against the exponential growth of
/// `S_k`. That growth is carried explicitly rather than suffered: the recurrence is run on the rescaled
/// `Ŝ_k = S_k / σ^k` for a fixed `σ` above the recurrence's own scale (`4α²d² + 12α|d| + 37`), and the factor
/// `σ^k / c_{k,l}` is accumulated as its own running ratio — unscaled, `S_k` overflows `f64` near `k = 82` for
/// a tight (`α = 13`) primitive 3 bohr off-centre, long before `c_{k,l}` catches it. Terms are generated until
/// eight consecutive coefficient norms fall below `1e-18` of the largest seen (and at least sixteen terms
/// exist), with a hard cap that panics rather than truncating silently. Only each term's [`sphere_row`] is
/// returned: the one consumer of the pieces is the sphere inner product in [`tseries_sum`].
fn harmonic_series(p: &Primitive, centre: [f64; 3], l: u32) -> HarmonicSeries {
    /// The cap behind the loud stop in [`harmonic_series`]'s docs.
    const MAX_TERMS: usize = 400;
    let d = [
        p.centre[0] - centre[0],
        p.centre[1] - centre[1],
        p.centre[2] - centre[2],
    ];
    let alpha = p.alpha;
    let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    // The recurrence scale of the rescaling in the docs: above `(∇ + 2αd)²`'s action on polynomials of degree
    // at most three (the `4α²d²` multiplication, the directional derivative against a degree-3 monomial, and
    // the Laplacian), so the rescaled iterates Ŝ_k = S_k/σ^k stay of order unity.
    let sigma = 4.0 * alpha * alpha * d2 + 12.0 * alpha * sqrt(d2) + 37.0;
    // (u − d)^n as a polynomial in u: the monomial (r − A)^n expanded about C. This is Ŝ_0 = S_0.
    let mut s_hat = Poly::mono(p.i, p.j, p.k).shifted([-d[0], -d[1], -d[2]]);
    // The `(u·d)^m` factors and their coefficients `(2α)^m/m!` for `m = 0..=l` depend on `d` and `α` only —
    // not on the term index `k` — so they are built once here instead of inside the term loop.
    let mut ud_powers: Vec<Poly> = Vec::with_capacity(l as usize + 1);
    let mut ud_coeffs: Vec<f64> = Vec::with_capacity(l as usize + 1);
    {
        let mut ud = Poly::constant(1.0);
        for m in 0..=l {
            ud_powers.push(ud.clone());
            ud_coeffs.push(powi(2.0 * alpha, m as i32) / factorial(m));
            ud = ud.mul_linear(d);
        }
    }
    // Only the coefficients the sphere inner product reads are kept (`sphere_row`): the polynomials
    // themselves are consumed by the norm below and by nothing else, so the series the caller holds is six
    // doubles per term instead of a polynomial per term.
    let mut series: Vec<[f64; 6]> = Vec::new();
    let mut ratio = 1.0f64; // σ^k / c_{k,l} at the current k
    let mut max_norm = 0.0f64;
    let mut quiet = 0usize;
    for k in 0..MAX_TERMS {
        // [e^{2αu·d} S_k]_l = Σ_{t=0}^{l} (2α)^{l−t}/(l−t)! · (u·d)^{l−t} · [S_k]_t, by total degree — with
        // Ŝ_k in place of S_k, the missing σ^k is restored by `ratio` below.
        // The homogeneous parts `[Ŝ_k]_t` for `t = 0..=l` in one pass over the terms (they partition the
        // term list, each part keeping the list's sorted order, as separate `homogeneous` calls would leave
        // them), instead of a filtered copy per part.
        let mut parts: [Vec<(u32, u32, u32, f64)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        for &(i, j, k, c) in &s_hat.terms {
            let degree = i + j + k;
            if degree <= l && (degree as usize) < 3 {
                parts[degree as usize].push((i, j, k, c));
            }
        }
        // The piece is built by one merge over every `(u·d)^{l−t} · [Ŝ_k]_t` product's terms instead of a
        // multiply and an `add_scaled` per `t`: each generated term carries the same coefficient the old
        // path's multiply-then-scale produced (`(c_u·c_s)·coeff`), and only the grouping of like-term sums
        // into each merge differs, at rounding level.
        let mut piece_terms: Vec<(u32, u32, u32, f64)> =
            Vec::with_capacity(parts.iter().map(|part| part.len()).sum::<usize>() * 12);
        for t in 0..=l {
            let st = Poly {
                terms: core::mem::take(&mut parts[t as usize]),
            };
            if st.is_zero() {
                continue;
            }
            let m = (l - t) as usize;
            let coeff = ud_coeffs[m];
            for &(iu, ju, ku, cu) in &ud_powers[m].terms {
                for &(is, js, ks, cs) in &st.terms {
                    piece_terms.push((iu + is, ju + js, ku + ks, (cu * cs) * coeff));
                }
            }
        }
        let mut piece = Poly::normalise(piece_terms);
        // Proj_l at degree l: identity for l = 0, 1 (constants and linears are harmonic); for l = 2 the traceless
        // part, P − r²ΔP/6 — likewise one merge: `piece`'s terms beside `−r²Δ(piece)/6`'s, the Laplacian's
        // per-term coefficients being the same products `laplacian` forms before its own merge.
        if l == 2 {
            let mut terms = piece.terms.clone();
            for &(i, j, k, c) in &piece.terms {
                // `−Δ(piece)/6` term by term, each then multiplied through by `r²` (the three pushes).
                if i >= 2 {
                    let scaled = (c * i as f64 * (i - 1) as f64) * (-1.0 / 6.0);
                    terms.push((i, j, k, scaled));
                    terms.push((i - 2, j + 2, k, scaled));
                    terms.push((i - 2, j, k + 2, scaled));
                }
                if j >= 2 {
                    let scaled = (c * j as f64 * (j - 1) as f64) * (-1.0 / 6.0);
                    terms.push((i + 2, j - 2, k, scaled));
                    terms.push((i, j, k, scaled));
                    terms.push((i, j - 2, k + 2, scaled));
                }
                if k >= 2 {
                    let scaled = (c * k as f64 * (k - 1) as f64) * (-1.0 / 6.0);
                    terms.push((i + 2, j, k - 2, scaled));
                    terms.push((i, j + 2, k - 2, scaled));
                    terms.push((i, j, k, scaled));
                }
            }
            piece = Poly::normalise(terms);
        }
        let projected = piece;
        let h = projected.scale(ratio);
        let norm: f64 = h.terms.iter().map(|&(_, _, _, c)| fabs(c)).sum();
        assert!(
            norm.is_finite(),
            "ECP harmonic series overflowed (α={alpha}, |d|²={d2}, l={l}, k={k}); \
             such a pair is normally removed by the Cauchy-Schwarz bound before reaching the series"
        );
        series.push(sphere_row(&h, l));
        if norm > max_norm {
            max_norm = norm;
        }
        if k >= 16 && norm <= 1e-18 * max_norm {
            quiet += 1;
            if quiet >= 8 {
                return series;
            }
        } else {
            quiet = 0;
        }
        // Ŝ_{k+1} = (∇ + 2αd)² Ŝ_k / σ, both derivatives taken on the current Ŝ_k; and the ratio advances by
        // σ / (2(k+1)(2l + 2k + 3)), the next factor of c_{k,l}.
        // Ŝ_{k+1} as one merge over the three pieces' terms (the scale, the directional derivative and the
        // Laplacian), each carrying the coefficient its separate operation would have applied — the same
        // per-term products, one merge instead of three.
        {
            let (fa, fb, fc) = (
                4.0 * alpha * alpha * d2 / sigma,
                4.0 * alpha / sigma,
                1.0 / sigma,
            );
            let mut terms: Vec<(u32, u32, u32, f64)> = Vec::with_capacity(s_hat.terms.len() * 7);
            for &(i, j, k, c) in &s_hat.terms {
                terms.push((i, j, k, c * fa));
                if i >= 1 {
                    terms.push((i - 1, j, k, (c * i as f64 * d[0]) * fb));
                }
                if j >= 1 {
                    terms.push((i, j - 1, k, (c * j as f64 * d[1]) * fb));
                }
                if k >= 1 {
                    terms.push((i, j, k - 1, (c * k as f64 * d[2]) * fb));
                }
                if i >= 2 {
                    terms.push((i - 2, j, k, (c * i as f64 * (i - 1) as f64) * fc));
                }
                if j >= 2 {
                    terms.push((i, j - 2, k, (c * j as f64 * (j - 1) as f64) * fc));
                }
                if k >= 2 {
                    terms.push((i, j, k - 2, (c * k as f64 * (k - 1) as f64) * fc));
                }
            }
            s_hat = Poly::normalise(terms);
        }
        ratio *= sigma / (2.0 * (k as f64 + 1.0) * (2.0 * l as f64 + 2.0 * k as f64 + 3.0));
    }
    panic!(
        "ECP harmonic series did not converge in {MAX_TERMS} terms (α={alpha}, |d|²={d2}, l={l})"
    );
}

fn factorial(m: u32) -> f64 {
    let mut result = 1.0;
    for n in 2..=m {
        result *= n as f64;
    }
    result
}

/// The coefficients the sphere inner product reads from one homogeneous degree-`l` harmonic polynomial, in
/// the order `(x^l, y^l, z^l, xy, xz, yz)` (the cross terms only at `l = 2`); unused slots ride along as zero.
fn sphere_row(poly: &Poly, l: u32) -> [f64; 6] {
    match l {
        0 => [poly.coeff(0, 0, 0), 0.0, 0.0, 0.0, 0.0, 0.0],
        1 => [
            poly.coeff(1, 0, 0),
            poly.coeff(0, 1, 0),
            poly.coeff(0, 0, 1),
            0.0,
            0.0,
            0.0,
        ],
        _ => [
            poly.coeff(2, 0, 0),
            poly.coeff(0, 2, 0),
            poly.coeff(0, 0, 2),
            poly.coeff(1, 1, 0),
            poly.coeff(1, 0, 1),
            poly.coeff(0, 1, 1),
        ],
    }
}

/// The sphere inner product `∫_{|û|=1} H_a(û) H_b(û) dΩ` of two homogeneous degree-`l` harmonic polynomials
/// (`l ≤ 2`) from their [`sphere_row`]s: `4π a₀b₀` at `l = 0`, `(4π/3) a·b` at `l = 1`, and `(8π/15) tr(AB)`
/// at `l = 2` for the traceless tensors `A`, `B` — in monomial coefficients the `l = 2` trace is the diagonal
/// products plus half the cross products (a monomial `xy` coefficient is `2A_xy`).
fn sphere_inner_row(a: &[f64; 6], b: &[f64; 6], l: u32) -> f64 {
    match l {
        0 => 4.0 * PI * a[0] * b[0],
        1 => (4.0 * PI / 3.0) * (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]),
        _ => {
            (8.0 * PI / 15.0)
                * (a[0] * b[0]
                    + a[1] * b[1]
                    + a[2] * b[2]
                    + 0.5 * (a[3] * b[3] + a[4] * b[4] + a[5] * b[5]))
        }
    }
}

/// `⟨a|e^{−β|r−C|²} P_l|b⟩` for two off-centre primitives from their harmonic series
/// ([`harmonic_series`]): `N_a N_b e^{−α_a d_a² − α_b d_b²} Σ_{k,k'} M_{kk'} ⟨H^{a,k}, H^{b,k'}⟩_sphere`, with
/// radial moments `M_{kk'} = ∫₀^∞ r^{2l+2k+2k'+2} e^{−pr²} dr`, `p = α_a + α_b + β`, satisfying
/// `M_{0,0} = √π/(4p^{3/2})` at `l = 0` (times `3/(2p)`, then `5/(2p)`, for `l = 1, 2`) and
/// `M_{k+1,k'} / M_{k,k'} = (l + k + k' + 3/2)/p`.
fn tseries_sum(
    a: &Primitive,
    b: &Primitive,
    ha: &[[f64; 6]],
    hb: &[[f64; 6]],
    centre: [f64; 3],
    beta: f64,
    l: u32,
) -> f64 {
    let p = a.alpha + b.alpha + beta;
    let mut m00 = sqrt(PI / p) / (4.0 * p);
    if l == 1 {
        m00 *= 3.0 / (2.0 * p);
    } else if l == 2 {
        m00 *= (3.0 / (2.0 * p)) * (5.0 / (2.0 * p));
    }
    // The series arrive as their `sphere_row`s ([`harmonic_series`]), so the double sum below multiplies
    // plain values instead of scanning term lists per pair.
    let lf = l as f64;
    let mut total = 0.0;
    let mut moment_k0 = m00;
    for (k, row_a) in ha.iter().enumerate() {
        if k > 0 {
            // M(k, 0) from M(k−1, 0).
            moment_k0 *= (lf + (k - 1) as f64 + 1.5) / p;
        }
        let mut moment = moment_k0;
        for (kp, row_b) in hb.iter().enumerate() {
            if kp > 0 {
                // M(k, kp) from M(k, kp−1).
                moment *= (lf + k as f64 + (kp - 1) as f64 + 1.5) / p;
            }
            total += moment * sphere_inner_row(row_a, row_b, l);
        }
    }
    let norms = a.norm()
        * b.norm()
        * exp(-a.alpha * dist2(a.centre, centre) - b.alpha * dist2(b.centre, centre));
    norms * total
}

/// `∫ polyA(r−A) polyB(r−B) exp(−α|r−A|² − α'|r−B|² − β|r−C|²) dr` — no primitive norms; the caller multiplies
/// those in. The three Gaussians merge at their weighted centre `W` with exponent `δ = α + α' + β`; both
/// polynomials are re-expanded about `W` and integrated against `e^{−δ|r−W|²}` by [`Poly::gauss_integral`].
// Three centres, three exponents, two polynomials, one beta: the call sites read plainly this way.
#[allow(clippy::too_many_arguments)]
fn moment3(
    ca: [f64; 3],
    alpha: f64,
    pa: &Poly,
    cb: [f64; 3],
    alpha2: f64,
    pb: &Poly,
    cc: [f64; 3],
    beta: f64,
) -> f64 {
    let delta = alpha + alpha2 + beta;
    let mut w = [0.0; 3];
    let mut constant = 0.0;
    for axis in 0..3 {
        w[axis] = (alpha * ca[axis] + alpha2 * cb[axis] + beta * cc[axis]) / delta;
        constant -=
            alpha * ca[axis] * ca[axis] + alpha2 * cb[axis] * cb[axis] + beta * cc[axis] * cc[axis];
        constant += delta * w[axis] * w[axis];
    }
    let qa = pa.shifted([w[0] - ca[0], w[1] - ca[1], w[2] - ca[2]]);
    let qb = pb.shifted([w[0] - cb[0], w[1] - cb[1], w[2] - cb[2]]);
    exp(constant) * qa.mul(&qb).gauss_integral(delta)
}

/// The `r^{2s*} h_l` component of a homogeneous polynomial `p` of degree `deg`: its angular-momentum-`l` part,
/// still carrying the `r^{2s*}` factor (`s* = (deg − l)/2`), zero when the parity or degree forbids it.
///
/// Extraction is the descending Laplacian recursion. Writing `p = Σ_s r^{2s} h_{deg−2s}` with `h` harmonic,
/// `Δ^j (r^{2s} h_d) = P(s, j) r^{2(s−j)} h_d` for a known `P` (and `0` for `j > s`, since `Δ h_d = 0`): starting
/// from the largest `j`, each `Δ^j p` determines one more `h` once the larger ones are subtracted.
fn harm_component(p: &Poly, deg: u32, l: u32) -> Poly {
    if deg < l || (deg - l) % 2 != 0 {
        return Poly::zero();
    }
    let s_star = (deg - l) / 2;
    let s_max = deg / 2;
    // Δ^j p for j = s_star..=s_max, by successive Laplacians of p.
    let mut laps: Vec<Poly> = Vec::new();
    let mut current = p.clone();
    for j in 0..=s_max {
        if j >= s_star {
            laps.push(current.clone());
        }
        if j < s_max {
            current = current.laplacian();
        }
    }
    // Descend: h at level s is what Δ^s p leaves after the levels above it are removed.
    let mut harmonics: Vec<Poly> = Vec::new();
    for level in (s_star..=s_max).rev() {
        let mut rem = laps[(level - s_star) as usize].clone();
        for above in (level + 1)..=s_max {
            let h_above = &harmonics[(s_max - above) as usize];
            if h_above.is_zero() {
                continue;
            }
            // P(above, level) r^{2(above-level)} h_above, subtracted.
            let coeff = lap_coeff(above, level, deg);
            let shifted = h_above.times_r2_pow(above - level);
            rem = rem.add_scaled(&shifted, -coeff);
        }
        let own = lap_coeff(level, level, deg);
        harmonics.push(rem.scale(1.0 / own));
    }
    // harmonics is indexed from the top: entry (s_max − s) holds h at level s. The component wanted is
    // r^{2 s*} h_l.
    let h_l = &harmonics[(s_max - s_star) as usize];
    h_l.times_r2_pow(s_star)
}

/// `P(s, j) = ∏_{t=0}^{j−1} 2(s−t)(2(s−t) + 2(deg−2s) + 1)`: the factor `Δ^j` lays on `r^{2s} h_{deg−2s}`.
fn lap_coeff(s: u32, j: u32, deg: u32) -> f64 {
    let mut product = 1.0;
    let d = deg as i64 - 2 * s as i64;
    for t in 0..j {
        let a = 2.0 * (s - t) as f64;
        product *= a * (a + 2.0 * d as f64 + 1.0);
    }
    product
}

/// A sparse polynomial in three variables: `(i, j, k, coeff)` terms, kept sorted by exponent tuple with like
/// terms combined. Degrees stay at the primitives' own (three, for the `f` shell) on the paths that remain:
/// the finite projection of [`harm_component`] and the small polynomials of [`harmonic_series`].
#[derive(Clone, Debug, PartialEq)]
struct Poly {
    terms: Vec<(u32, u32, u32, f64)>,
}

impl Poly {
    fn zero() -> Self {
        Poly { terms: Vec::new() }
    }

    fn is_zero(&self) -> bool {
        self.terms.iter().all(|&(_, _, _, c)| c == 0.0)
    }

    fn constant(c: f64) -> Self {
        if c == 0.0 {
            Poly::zero()
        } else {
            Poly {
                terms: alloc::vec![(0, 0, 0, c)],
            }
        }
    }

    fn mono(i: u32, j: u32, k: u32) -> Self {
        Poly {
            terms: alloc::vec![(i, j, k, 1.0)],
        }
    }

    /// Sort by exponent tuple and merge like terms, dropping exact zeros.
    fn normalise(mut terms: Vec<(u32, u32, u32, f64)>) -> Self {
        terms.sort_unstable_by(|x, y| x.0.cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
        let mut out: Vec<(u32, u32, u32, f64)> = Vec::with_capacity(terms.len());
        for (i, j, k, c) in terms {
            if let Some(last) = out.last_mut() {
                if last.0 == i && last.1 == j && last.2 == k {
                    last.3 += c;
                    continue;
                }
            }
            out.push((i, j, k, c));
        }
        out.retain(|&(_, _, _, c)| c != 0.0);
        Poly { terms: out }
    }

    fn mul(&self, other: &Poly) -> Poly {
        let mut terms = Vec::with_capacity(self.terms.len() * other.terms.len());
        for &(i1, j1, k1, c1) in &self.terms {
            for &(i2, j2, k2, c2) in &other.terms {
                terms.push((i1 + i2, j1 + j2, k1 + k2, c1 * c2));
            }
        }
        Poly::normalise(terms)
    }

    /// Multiply by the linear form `d0·x + d1·y + d2·z`.
    fn mul_linear(&self, d: [f64; 3]) -> Poly {
        let mut terms = Vec::with_capacity(self.terms.len() * 3);
        for &(i, j, k, c) in &self.terms {
            if d[0] != 0.0 {
                terms.push((i + 1, j, k, c * d[0]));
            }
            if d[1] != 0.0 {
                terms.push((i, j + 1, k, c * d[1]));
            }
            if d[2] != 0.0 {
                terms.push((i, j, k + 1, c * d[2]));
            }
        }
        Poly::normalise(terms)
    }

    /// Substitute each variable `x` by `(x + sx, y + sy, z + sz)` — re-expansion about a shifted origin, by three
    /// axis passes of the binomial theorem.
    fn shifted(&self, s: [f64; 3]) -> Poly {
        let mut current = self.clone();
        for axis in 0..3 {
            if s[axis] == 0.0 {
                continue;
            }
            let mut terms = Vec::new();
            for &(i, j, k, c) in &current.terms {
                let n = [i, j, k][axis];
                for t in 0..=n {
                    let coeff = c * binom(n, t) * powi(s[axis], (n - t) as i32);
                    let mut key = [i, j, k];
                    key[axis] = t;
                    terms.push((key[0], key[1], key[2], coeff));
                }
            }
            current = Poly::normalise(terms);
        }
        current
    }

    /// The coefficient of one monomial (zero when absent). Term lists are short here — degree at most three
    /// in every [`harmonic_series`] polynomial — so a linear scan is the whole lookup.
    fn coeff(&self, i: u32, j: u32, k: u32) -> f64 {
        self.terms
            .iter()
            .find(|&&(a, b, c, _)| a == i && b == j && c == k)
            .map(|&(_, _, _, c)| c)
            .unwrap_or(0.0)
    }

    fn laplacian(&self) -> Poly {
        let mut terms = Vec::new();
        for &(i, j, k, c) in &self.terms {
            if i >= 2 {
                terms.push((i - 2, j, k, c * i as f64 * (i - 1) as f64));
            }
            if j >= 2 {
                terms.push((i, j - 2, k, c * j as f64 * (j - 1) as f64));
            }
            if k >= 2 {
                terms.push((i, j, k - 2, c * k as f64 * (k - 1) as f64));
            }
        }
        Poly::normalise(terms)
    }

    /// Multiply by `(x² + y² + z²)^pow`.
    fn times_r2_pow(&self, pow: u32) -> Poly {
        let mut out = self.clone();
        for _ in 0..pow {
            out = out.mul(&Poly {
                terms: alloc::vec![(2, 0, 0, 1.0), (0, 2, 0, 1.0), (0, 0, 2, 1.0)],
            });
        }
        out
    }

    fn scale(&self, f: f64) -> Poly {
        Poly {
            terms: self
                .terms
                .iter()
                .map(|&(i, j, k, c)| (i, j, k, c * f))
                .collect(),
        }
    }

    fn add_scaled(&self, other: &Poly, f: f64) -> Poly {
        let mut terms = Vec::with_capacity(self.terms.len() + other.terms.len());
        terms.extend_from_slice(&self.terms);
        for &(i, j, k, c) in &other.terms {
            terms.push((i, j, k, c * f));
        }
        Poly::normalise(terms)
    }

    /// `∫ p(r) exp(−δ|r|²) dr` by per-axis Gaussian moments: odd powers vanish, even ones recurse
    /// `M_{n+2} = M_n (n+1)/(2δ)` from `M_0 = √(π/δ)`.
    fn gauss_integral(&self, delta: f64) -> f64 {
        let mut max_deg = 0u32;
        for &(i, j, k, _) in &self.terms {
            if i > max_deg {
                max_deg = i;
            }
            if j > max_deg {
                max_deg = j;
            }
            if k > max_deg {
                max_deg = k;
            }
        }
        let mut moments = alloc::vec![0.0; max_deg as usize + 1];
        moments[0] = sqrt(PI / delta);
        let mut n = 0usize;
        while n + 2 < moments.len() {
            moments[n + 2] = moments[n] * (n + 1) as f64 / (2.0 * delta);
            n += 1;
        }
        let mut total = 0.0;
        for &(i, j, k, c) in &self.terms {
            total += c * moments[i as usize] * moments[j as usize] * moments[k as usize];
        }
        total
    }
}

fn binom(n: u32, t: u32) -> f64 {
    let mut result = 1.0;
    let mut i = 0;
    while i < t {
        result *= (n - i) as f64 / (i + 1) as f64;
        i += 1;
    }
    result
}

fn powi(x: f64, e: i32) -> f64 {
    if e >= 0 {
        let mut result = 1.0;
        for _ in 0..e {
            result *= x;
        }
        result
    } else {
        let mut result = 1.0;
        for _ in 0..(-e) {
            result /= x;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gaussian::Primitive;

    fn single(l: i32, beta: f64, coeff: f64) -> Ecp {
        let mut semilocal = [Channel::new([(0.0, 0.0); MAX_TERMS], 0); CHANNELS];
        let mut local = Channel::new([(0.0, 0.0); MAX_TERMS], 0);
        if l < 0 {
            local = Channel::new([(beta, coeff), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)], 1);
        } else {
            semilocal[l as usize] =
                Channel::new([(beta, coeff), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)], 1);
        }
        Ecp {
            core_electrons: 60,
            local,
            semilocal,
        }
    }

    /// Local term on an `s` primitive: `⟨e^{−βr²}⟩ = (2α/(2α+β))^{3/2}` at unit coefficient — the one case with a
    /// closed form, and the calibration every other number here was measured against.
    #[test]
    fn local_on_s_is_the_closed_form() {
        let ecp = single(-1, 3.0, 7.0);
        let a = Primitive::s([0.0; 3], 20.115299);
        let got = matrix_element(&a, &a, &ecp, [0.0; 3]);
        assert!(fabs(got - 6.284_140_806_391_831) < 1e-12, "{got}");
    }

    /// The `d` block against PySCF (`int1e_ecp` through a one-term custom ECP, `β = 3`, `c = 7`, `α = 2`),
    /// translated into this crate's normalisation by dividing out `g(w_a) g(w_b)` (module docs): the `xx`
    /// diagonal, `xy` at its traceless ratio, the `xx–yy` coupling negative at half the diagonal.
    #[test]
    fn d_block_l2_matches_pyscf() {
        let ecp = single(2, 3.0, 7.0);
        let xx = Primitive::component([0.0; 3], 2.0, 2, 0);
        let xy = Primitive::component([0.0; 3], 2.0, 2, 3);
        let yy = Primitive::component([0.0; 3], 2.0, 2, 1);
        let dxx = matrix_element(&xx, &xx, &ecp, [0.0; 3]);
        let dxy = matrix_element(&xy, &xy, &ecp, [0.0; 3]);
        let cross = matrix_element(&xx, &yy, &ecp, [0.0; 3]);
        assert!(fabs(dxx - 0.438_815_896_1) < 1e-9, "{dxx}");
        assert!(fabs(dxy - 0.987_335_766_2) < 1e-9, "{dxy}");
        assert!(fabs(cross + 0.219_407_948_1) < 1e-9, "{cross}");
    }

    /// The `f` block's `l = 1` diagonal, PySCF's probe values (`0.850781`, `0.094531`) divided by `g_a g_b`
    /// into this crate's normalisation: pure cubes against mixed at `(3/5)² : (1/5)²` — the harmonic weights.
    /// The probe literals carry six decimals, hence the looser bound on the mixed cube.
    #[test]
    fn f_block_l1_matches_pyscf() {
        let ecp = single(1, 3.0, 7.0);
        let xxx = Primitive::component([0.0; 3], 2.0, 3, 0);
        let xxy = Primitive::component([0.0; 3], 2.0, 3, 3);
        let dxxx = matrix_element(&xxx, &xxx, &ecp, [0.0; 3]);
        let dxxy = matrix_element(&xxy, &xxy, &ecp, [0.0; 3]);
        assert!(fabs(dxxx - 0.473_921_005_7) < 1e-6, "{dxxx}");
        assert!(fabs(dxxy - 0.263_288_828_7) < 2e-6, "{dxxy}");
    }

    /// Both primitives off-centre: the T-series path, against PySCF's `8.819889132e-05` for displaced
    /// `α = 0.7` `s` primitives at `(0,0,3)` and `(1.5,0.5,2.5)` in the `l = 1` channel — a value no finite
    /// projection produces, and the gate on the T-series' convergence and signs.
    #[test]
    fn displaced_s_s_l1_matches_pyscf() {
        let ecp = single(1, 3.0, 7.0);
        let a = Primitive::s([0.0, 0.0, 3.0], 0.7);
        let b = Primitive::s([1.5, 0.5, 2.5], 0.7);
        let got = matrix_element(&a, &b, &ecp, [0.0; 3]);
        assert!(fabs(got - 8.819_889_132e-05) < 1e-11, "{got}");
    }

    /// Both primitives off-centre with angular momentum of their own: displaced `pz`–`pz` against PySCF's
    /// `int1e_ecp` through one-term custom ECPs (core set to zero there, so the channel element stands alone;
    /// `p` shapes carry `g = 1`, so no convention translation intervenes). The displaced monomial
    /// `(u − d)^n` is not homogeneous, which is exactly what the T-series' `S_k` recurrence absorbs.
    #[test]
    fn displaced_pz_pz_matches_pyscf_channels() {
        let pz = Primitive::component([0.0, 0.0, ZH], 0.8, 1, 2);
        let cases: [(i32, f64, f64); 6] = [
            (0, 2.39491, 8.985_464_714_328_37e-05),
            (0, 4.78982, 1.123_252_745_927_06e-05),
            (1, 2.39491, 0.000_162_074_987_386_518),
            (1, 4.78982, 1.512_199_220_954_36e-05),
            (2, 2.39491, 0.000_111_514_870_226_87),
            (2, 4.78982, 7.228_686_072_835_44e-06),
        ];
        for (l, beta, want) in cases {
            let ecp = single(l, beta, 1.0);
            let got = matrix_element(&pz, &pz, &ecp, [0.0; 3]);
            assert!(
                fabs(got - want) < 1e-12,
                "l={l} beta={beta}: {got} vs {want}"
            );
        }
    }

    /// One-sided projection: `s` on the centre against displaced `pz` in the `l = 1` channel is exactly zero —
    /// `P_1` annihilates the centred `s`, and PySCF returns the same zero.
    /// Au at the origin, H at 1.6 Å on the z axis, in bohr: the geometry the PySCF references in
    /// `tests/fixtures` were computed at (1.6 × 1.8897261246257702).
    const ZH: f64 = 3.023_561_799_401_232_3;

    /// AuH's 42 contracted functions from the committed def2-SVP fixture, Au first then H — the file's shell
    /// order, which is PySCF's shell order (6s, 3p, 2d, 1f on Au; 2s, 1p on H).
    fn auh_functions() -> [crate::contraction::Function; 42] {
        let text = include_str!("../tests/fixtures/au-def2-svp.json");
        let au = crate::basis::basis_cartesian(text, 79).expect("gold is in the fixture");
        let h = crate::basis::basis_cartesian(text, 1).expect("hydrogen is in the fixture");
        assert_eq!(au.functions(), 37, "def2-SVP gold, Cartesian");
        assert_eq!(h.functions(), 5, "def2-SVP hydrogen, Cartesian");
        let placeholder = crate::contraction::Function::new(&[Primitive::s([0.0; 3], 1.0)], &[1.0]);
        let mut functions = [placeholder; 42];
        let n_au =
            crate::contraction::placement([0.0; 3], &au, &mut functions).expect("room for gold");
        let n_h = crate::contraction::placement([0.0, 0.0, ZH], &h, &mut functions[n_au..])
            .expect("room for hydrogen");
        assert_eq!(n_au + n_h, 42);
        functions
    }

    /// PySCF index → ours, for the one place the orders differ: the Cartesian `d` and `f` blocks. PySCF runs
    /// `d` as xx, xy, xz, yy, yz, zz and `f` as xxx, xxy, xxz, xyy, xyz, xzz, yyy, yyz, yzz, zzz;
    /// [`Primitive::component`] runs `d` as xx, yy, zz, xy, xz, yz and `f` as xxx, yyy, zzz, xxy, xxz,
    /// xyy, yyz, xzz, yzz, xyz. Everything else — and all of hydrogen — is in the same order.
    fn pyscf_to_ours() -> [usize; 42] {
        let mut map = [0usize; 42];
        for (i, slot) in map.iter_mut().enumerate() {
            *slot = i;
        }
        let d = [0usize, 3, 4, 1, 5, 2];
        for base in [15usize, 21] {
            for (p, o) in d.iter().enumerate() {
                map[base + p] = base + o;
            }
        }
        let f = [0usize, 3, 4, 5, 9, 7, 1, 6, 8, 2];
        for (p, o) in f.iter().enumerate() {
            map[27 + p] = 27 + o;
        }
        map
    }

    /// On-centre rotational symmetry, the cheap probe: `xx`, `yy`, `zz` diagonals of the full def2 gold ECP
    /// at one exponent must agree bit-for-bit-ish, and so must the pure `f` cubes. Any axis-asymmetric
    /// accident in the polynomial machinery shows here in milliseconds, before the 42-function gate.
    #[test]
    fn on_centre_diagonals_are_axis_symmetric() {
        let ecp = AU_DEF2;
        let mut d = [0.0; 3];
        for (axis, slot) in d.iter_mut().enumerate() {
            let p = Primitive::component([0.0; 3], 2.0, 2, axis);
            *slot = matrix_element(&p, &p, &ecp, [0.0; 3]);
        }
        assert!(
            fabs(d[0] - d[1]) < 1e-12 && fabs(d[0] - d[2]) < 1e-12,
            "d diagonals {d:?}"
        );
        let mut f = [0.0; 3];
        for (axis, slot) in f.iter_mut().enumerate() {
            let p = Primitive::component([0.0; 3], 2.0, 3, axis);
            *slot = matrix_element(&p, &p, &ecp, [0.0; 3]);
        }
        assert!(
            fabs(f[0] - f[1]) < 1e-12 && fabs(f[0] - f[2]) < 1e-12,
            "f diagonals {f:?}"
        );
    }

    /// The whole AuH core Hamiltonian with the ECP — reduced nuclear attraction (19 on Au) plus every ECP
    /// term — against PySCF 2.15.1 (`tests/fixtures/auh-hcore-def2svp-ecp.txt`), element by element. This is
    /// the gate the Python model was validated at (3.4e-10 on the ECP part alone); here the kinetic and
    /// nuclear parts ride along, so a sign error anywhere in the attraction path shows.
    #[test]
    fn auh_hcore_with_ecp_matches_pyscf() {
        let functions = auh_functions();
        let nuclei = [([0.0; 3], 19.0), ([0.0, 0.0, ZH], 1.0)];
        let ecps = [([0.0; 3], AU_DEF2)];
        let integrals = crate::contraction::assemble_ecp(&functions, &nuclei, &ecps);
        assert_eq!(integrals.n, 42);
        let text = include_str!("../tests/fixtures/auh-hcore-def2svp-ecp.txt");
        let mut reference = [[0.0f64; 42]; 42];
        let mut row = 0usize;
        for line in text.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            for (col, tok) in line.split_whitespace().enumerate() {
                reference[row][col] = tok.parse::<f64>().expect("fixture number");
            }
            row += 1;
        }
        assert_eq!(row, 42);
        let map = pyscf_to_ours();
        // PySCF's functions are g(w) times ours (module docs), so its elements are g_i g_j times ours. The
        // shapes per PySCF index: Au's 6 s and 3 p shells are 1; each d shell runs xx, xy, xz, yy, yz, zz;
        // the f shell runs xxx, xxy, xxz, xyy, xyz, xzz, yyy, yyz, yzz, zzz; hydrogen is all 1.
        let mut g = [1.0f64; 42];
        let gd = [
            factor(2, 0, 0),
            factor(1, 1, 0),
            factor(1, 1, 0),
            factor(2, 0, 0),
            factor(1, 1, 0),
            factor(2, 0, 0),
        ];
        for base in [15usize, 21] {
            for (slot, value) in g[base..base + 6].iter_mut().zip(&gd) {
                *slot = *value;
            }
        }
        let gf = [
            factor(3, 0, 0),
            factor(2, 1, 0),
            factor(2, 1, 0),
            factor(2, 1, 0),
            factor(1, 1, 1),
            factor(2, 1, 0),
            factor(3, 0, 0),
            factor(2, 1, 0),
            factor(2, 1, 0),
            factor(3, 0, 0),
        ];
        for (slot, value) in g[27..37].iter_mut().zip(&gf) {
            *slot = *value;
        }
        let mut worst = 0.0f64;
        let mut at = (0usize, 0usize);
        let mut bad = alloc::string::String::new();
        let mut nbad = 0usize;
        for i in 0..42 {
            for j in 0..42 {
                let ours = g[i] * g[j] * integrals.h[map[i]][map[j]];
                let diff = fabs(ours - reference[i][j]);
                if diff > worst {
                    worst = diff;
                    at = (i, j);
                }
                if diff > 1e-6 {
                    nbad += 1;
                    if nbad <= 12 {
                        bad.push_str(&alloc::format!(
                            "({i},{j}) ours {ours} ref {}\n",
                            reference[i][j]
                        ));
                    }
                }
            }
        }
        assert!(
            worst < 1e-8,
            "worst |Δh| {worst} at PySCF indices {at:?}, {nbad} elements >1e-6:\n{bad}"
        );
    }

    /// The closed-shell energy on the same footing: 20 valence electrons, the ECP seated on gold, reduced
    /// charges in the nuclei — [`crate::contraction::solve_ecp`] against PySCF's converged KRHF total,
    /// −135.343860753679 Ha. [`Solution::energy`](crate::rhf::Solution::energy) on the molecular path already
    /// carries the nuclear repulsion (19/ZH at the reduced charges), which is the convention PySCF's total
    /// uses too, so the comparison is direct — and basis-convention-free, since the g factors of the hcore
    /// gate cancel in an eigenvalue.
    #[test]
    fn auh_energy_with_ecp_matches_pyscf() {
        let functions = auh_functions();
        let nuclei = [([0.0; 3], 19.0), ([0.0, 0.0, ZH], 1.0)];
        let ecps = [([0.0; 3], AU_DEF2)];
        let solution = crate::contraction::solve_ecp(&functions, &nuclei, &ecps, 20, 200);
        assert!(
            fabs(solution.energy - (-135.343_860_753_679)) < 1e-6,
            "AuH ECP total {}",
            solution.energy
        );
    }

    #[test]
    fn centred_s_against_displaced_pz_vanishes() {
        let ecp = single(1, 3.0, 7.0);
        let a = Primitive::s([0.0; 3], 2.0);
        let b = Primitive::component([0.0, 0.0, 3.0233], 2.0, 1, 2);
        let got = matrix_element(&a, &b, &ecp, [0.0; 3]);
        assert_eq!(got, 0.0);
    }
}
