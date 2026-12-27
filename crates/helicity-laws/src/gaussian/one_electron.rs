//! The one-electron integrals: overlap, kinetic energy and the dipole moment, general in `i j k` at any two
//! centres.
//!
//! None of them needs a potential, which is why they were the first integrals the basis could gate.

use helicity_dmath::{pow, sqrt, PI};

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

/// `⟨a|∂x|b⟩` along one axis: the gradient overlap, `∂/∂x` acting on the **right** primitive.
///
/// `∂_x (x−B_x)^j e^{−β(x−B_x)²} = [j (x−B_x)^{j−1} − 2β (x−B_x)^{j+1}] e^{−β(x−B_x)²}` turns the
/// differentiated axis into two overlap-like terms and leaves the other two axes as plain overlaps —
/// the same reduction [`kinetic`] uses, with one derivative instead of two. It is the momentum
/// operator's raw material (`⟨a|p̂|b⟩ = −i⟨a|∇|b⟩`) and, by translation, minus the centre derivative
/// of the overlap: `⟨a|∂x|b⟩ = −∂⟨a|b⟩/∂B_x`, which is how the tests check it.
#[allow(clippy::needless_range_loop)] // the index is the Cartesian axis
pub fn gradient_overlap(a: &Primitive, b: &Primitive, axis: usize) -> f64 {
    let (p, gamma, k) = product(a, b);
    let la = a.powers()[axis];
    let lb = b.powers()[axis];
    let mut e = [0.0; MAX_T + 1];
    let mut term = 0.0;
    if lb >= 1 {
        hermite(
            la,
            lb - 1,
            p[axis] - a.centre[axis],
            p[axis] - b.centre[axis],
            gamma,
            &mut e,
        );
        term += lb as f64 * e[0];
    }
    hermite(
        la,
        lb + 1,
        p[axis] - a.centre[axis],
        p[axis] - b.centre[axis],
        gamma,
        &mut e,
    );
    term -= 2.0 * b.alpha * e[0];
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
    a.norm() * b.norm() * k * pow(PI / gamma, 1.5) * term
}

/// `⟨a|r|b⟩`, the dipole integral: the three components of the first moment of the `ab` density.
///
/// It needs no new machinery, because multiplying by a coordinate is a *shift* of one exponent:
///
/// ```text
/// x (x − A_x)^i = (x − A_x)^{i+1} + A_x (x − A_x)^i,
/// ```
///
/// so `⟨a|x|b⟩ = (N_a/N_{a⁺}) ⟨a⁺|b⟩ + A_x ⟨a|b⟩`, where `a⁺` is `a` with its `x` power raised by one and every
/// other quantum number untouched. The normalisation ratio is a number rather than an integral,
///
/// ```text
/// N_i / N_{i+1} = √(2i + 1) / (2√α),
/// ```
///
/// which follows from the normalisation constant of a Cartesian Gaussian and nothing else. The overlap on the
/// right is [`overlap`], so this integral inherits B3.11a's gates instead of asking for new ones — and
/// `tests.rs` checks it against a Cartesian quadrature of `r g_a g_b` anyway, because an identity this cheap is
/// exactly the kind that is wrong in the direction one did not think about.
///
/// The `A_x` term is why the integral is not translation invariant by itself: it is the moment about the *origin*,
/// so moving the origin moves it. The dipole *moment of a neutral molecule* is invariant, and that is the gate
/// [`crate::contraction`] carries.
pub fn dipole(a: &Primitive, b: &Primitive) -> [f64; 3] {
    let mut moment = [0.0; 3];
    let s = overlap(a, b);
    for (axis, component) in moment.iter_mut().enumerate() {
        let mut raised = *a;
        match axis {
            0 => raised.i += 1,
            1 => raised.j += 1,
            _ => raised.k += 1,
        }
        let power = a.powers()[axis] as f64;
        let ratio = sqrt(2.0 * power + 1.0) / (2.0 * sqrt(a.alpha));
        *component = ratio * overlap(&raised, b) + a.centre[axis] * s;
    }
    moment
}
