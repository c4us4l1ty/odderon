//! Overlap and kinetic energy, general in `i j k` at any two centres.
//!
//! Neither needs a potential, which is why they were the first two integrals the basis could gate.

use helicity_dmath::{pow, PI};

use super::product::{hermite, product};
use super::{Primitive, MAX_T};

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
