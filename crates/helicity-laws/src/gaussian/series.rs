//! One differentiated Boys function, held as a list of terms.
//!
//! Differentiating `F_m(t)` against `P` is what turns a Gaussian pair into an angular integral, and doing it term
//! by term keeps the angular order as *data* rather than as a formula per angular momentum.

use helicity_dmath::ipow;

use super::boys;

/// One term of a differentiated Boys function: `coef · F_m(T) · W_x^px · W_y^py · W_z^pz`, where `W = P − C`.
///
/// The Coulomb potential of a Gaussian is `(2π/γ)F₀(γ|P−C|²)`, and every angular integral in this file is a
/// derivative of it. Keeping the derivative as a *sum of terms* rather than as a formula per order means one
/// routine differentiates, one evaluates, and the order is data — which is the difference between a file that can
/// be checked against a quadrature and a file of hand-derived special cases.
#[derive(Clone, Copy)]
struct Term {
    coef: f64,
    m: u32,
    power: [u32; 3],
}

/// A term list, sized for the worst case: `2^(l_a+l_b+l_c+l_d)` terms with every angular momentum at `f`.
const MAX_TERMS: usize = 64;

/// A differentiated Boys function, held as a list of [`Term`]s.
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

    /// The value of the list at `W` and `T`.
    #[allow(clippy::needless_range_loop)] // the index is the Cartesian axis, and it indexes two arrays
    pub(super) fn evaluate(&self, w: [f64; 3], t: f64) -> f64 {
        let mut total = 0.0;
        for term in self.items[..self.len].iter() {
            let mut value = term.coef * boys(term.m, t);
            for axis in 0..3 {
                value *= ipow(w[axis], term.power[axis]);
            }
            total += value;
        }
        total
    }
}
