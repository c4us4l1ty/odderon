//! One differentiated Boys function, held as a list of terms.
//!
//! Differentiating `F_m(t)` against `P` is what turns a Gaussian pair into an angular integral, and doing it term
//! by term keeps the angular order as *data* rather than as a formula per angular momentum.

use helicity_dmath::ipow;

/// One term of a differentiated Boys function: `coef · F_m(T) · W_x^px · W_y^py · W_z^pz`, where `W = P − C`.
///
/// `m` and the powers are bytes: no reader differentiates more than seventy-five times in all (twenty-five per
/// axis for two `f` pairs at the compiled bound), so the fields are far from their limit, and the packing halves
/// the workspace a `seed` or a `differentiate` initialises — at 1024 terms that initialisation, not the
/// arithmetic, is what a single-term list costs.
///
/// The Coulomb potential of a Gaussian is `(2π/γ)F₀(γ|P−C|²)`, and every angular integral in this file is a
/// derivative of it. Keeping the derivative as a *sum of terms* rather than as a formula per order means one
/// routine differentiates, one evaluates, and the order is data — which is the difference between a file that can
/// be checked against a quadrature and a file of hand-derived special cases.
#[derive(Clone, Copy)]
struct Term {
    coef: f64,
    m: u8,
    power: [u8; 3],
}

/// A term list, sized for the worst case the reader can hand it: `1024` terms, and the number is measured.
///
/// Three claims were wrong here before a `d` arrived, and each of them is worth naming.
///
/// The constant was `64`, on a comment that said `2^(l_a+l_b+l_c+l_d)` "with every angular momentum at `f`" — an
/// expression that at `f` is 2¹², not 64, so the comment and its own arithmetic never agreed. The guard is
/// `2·len ≤ MAX_TERMS`, and the first `d`–`d` electron-repulsion integral tripped it while computing an entirely
/// ordinary number: with a `d` on all four centres the differentiation runs to eight orders in one axis.
///
/// The second guess was that `t` differentiations in one axis leave `t + 1` terms, so eight orders spread 3/3/2
/// would be `4·4·3 = 48`. **Measured, the truth is 70 — at eight orders in a *single* axis.** The powers spread
/// across parities as the derivative recurs, so the doubling dominates the spread, and the widest list is the one
/// in one axis rather than the one spread evenly. That measurement is pinned in
/// `the_series_is_big_enough_for_every_d_it_can_be_asked`, which fails if this constant stops covering it.
///
/// So the requirement is `2 · 70 = 140`, and `256` was the next power of two above it — 6 KiB of stack per live
/// list, twice that inside `differentiate`.
///
/// Then `f` arrived (def2-SVP's gold shell), and with it the case that comment used to wave at: twelve orders in
/// one axis measure **924** terms live, the list before the last differentiation holding 462, so the guard wants
/// `2 · 462 = 924 ≤ MAX_TERMS` and `1024` is the next power of two above — 24 KiB per live list. The measurement
/// is pinned in `the_series_is_big_enough_for_every_f_it_can_be_asked`, extended from the `d` enumeration, and
/// the guard still panics rather than truncating: a truncated derivative series is a wrong integral that returns.
pub(super) const MAX_TERMS: usize = 1024;

/// A differentiated Boys function, held as a list of [`Term`]s.
#[derive(Clone)]
pub(super) struct Series {
    items: [Term; MAX_TERMS],
    len: usize,
}

impl Series {
    /// The undifferentiated term, `coef · F₀`.
    pub(super) fn seed(coef: f64) -> Self {
        let mut items = [Term {
            coef: 0.0,
            m: 0,
            power: [0; 3],
        }; MAX_TERMS];
        items[0] = Term {
            coef,
            m: 0,
            power: [0; 3],
        };
        Self { items, len: 1 }
    }

    /// `∂/∂P_axis` of every term.
    ///
    /// `∂_x F_m(T) = −2k W_x F_{m+1}(T)` with `T = k|W|²`, and the product rule on `W^p` gives one more term per
    /// existing one when that axis has a power. The `W_x` from the Boys derivative is *not* folded into the
    /// coefficient — it raises the power, which is the bug that cost this file an evening in the prototype: folding
    /// it in as well double-counts it, and the s-only gate cannot see the difference because `W_x = 0` there.
    pub(super) fn differentiate(&self, axis: usize, k: f64) -> Self {
        assert!(
            2 * self.len <= MAX_TERMS,
            "the derivative series outgrew its {} terms",
            MAX_TERMS
        );
        let mut items = [Term {
            coef: 0.0,
            m: 0,
            power: [0; 3],
        }; MAX_TERMS];
        let mut len = 0;
        for term in self.items[..self.len].iter() {
            let mut power = term.power;
            power[axis] += 1;
            items[len] = Term {
                coef: -2.0 * k * term.coef,
                m: term.m + 1,
                power,
            };
            len += 1;
            if term.power[axis] >= 1 {
                let mut power = term.power;
                power[axis] -= 1;
                items[len] = Term {
                    coef: term.coef * term.power[axis] as f64,
                    m: term.m,
                    power,
                };
                len += 1;
            }
        }
        Self { items, len }
    }

    /// How many terms the list holds. Test-only, and deliberately so: it exists for the test that *measures* the
    /// widest series the reader can ask for, because a capacity argued about in a comment is a capacity nobody has
    /// counted. Nothing in the kernel has an opinion about the size of its own workspace.
    #[cfg(test)]
    pub(super) fn terms(&self) -> usize {
        self.len
    }

    /// The value of the list at `W`, against `boys_values[m] = F_m(T)` for the `T` every term shares.
    ///
    /// One integral evaluation differentiates at one `T`, so its Boys values are a table of at most
    /// seventy-five entries computed once (the potential loops do this) rather than a call per term:
    /// a `d`–`d` list carries dozens of terms over dozens of Hermite triples, all at the one `T`.
    #[allow(clippy::needless_range_loop)] // the index is the Cartesian axis, and it indexes two arrays
    pub(super) fn evaluate_with(&self, w: [f64; 3], boys_values: &[f64]) -> f64 {
        let mut total = 0.0;
        for term in self.items[..self.len].iter() {
            let mut value = term.coef * boys_values[term.m as usize];
            for axis in 0..3 {
                value *= ipow(w[axis], term.power[axis] as u32);
            }
            total += value;
        }
        total
    }
}
