//! Contracted Gaussians: a basis function is a sum of primitives — B3.11e, where a real basis set becomes a
//! calculation.
//!
//! [`crate::gaussian`] integrates one primitive against another, and every gate up to B3.11d ran on a basis where
//! that was the end of the story: one primitive, one function. No published basis set is shaped that way. A basis
//! set is a list of **shells**, each a set of primitives sharing a centre and an angular momentum, with one
//! coefficient column per angular momentum that says how much of each primitive each function takes:
//!
//! ```text
//! φ_p(r) = Σ_a c_{pa} N_a (x−X)^i (y−Y)^j (z−Z)^k exp(−α_a |r−R|²).
//! ```
//!
//! So the integral layer has to sum over pairs of primitives inside a pair of functions, and that is the whole of
//! what this file does:
//!
//! ```text
//! S_{pq} = Σ_a Σ_b c_{pa} c_{qb} ⟨g_a|g_b⟩,
//! (pq|rs) = Σ_a Σ_b Σ_c Σ_d c_{pa} c_{qb} c_{rc} c_{sd} (g_a g_b|g_c g_d),
//! ```
//!
//! with the same sum for `T` and `V`. Nothing in the SCF loop changes: it is handed `S`, `T`, `V`, `H`, the ERI
//! tensor and the nuclear repulsion whatever the basis was — that separation is why
//! [`crate::gaussian_rhf::roothaan`] exists.
//!
//! ## Three shapes, one code path
//!
//! The three things a real basis set does that a naive reader gets wrong all fall out of [`placement`]:
//!
//! * **Segmentation.** 6-31G's oxygen is `6s` then `3s` then `1s` over the same axis — three functions sharing the
//!   same ten primitives, each taking a different column of them.
//! * **General contraction**, the `sp` shell: two functions of *different* angular momentum sharing one exponent
//!   set. The `s` column is one function; the `p` column is three, because a `p` function is three Cartesian
//!   components, and all three share the exponent set and the coefficient column.
//! * **The no-op contraction**: a column with one primitive and a unit coefficient, which is what 6-31G's hydrogen
//!   valence function is. It is not a primitive that needs special handling — it is a one-term sum.
//!
//! ## Normalisation, and why the coefficients are divided by a square root
//!
//! A basis set's coefficients multiply *normalised* primitives, and the resulting function is then normalised
//! itself. So the function's raw self-overlap `Q = Σ_ab d_a d_b ⟨g_a|g_b⟩` is computed once, and every coefficient
//! is divided by `√Q`. Two consequences worth stating because the gates use both:
//!
//! * Every contracted function has **unit self-overlap**, so the diagonal of `S` is exactly 1 and a density matrix
//!   means the same thing here as it does in the uncontracted code.
//! * A one-primitive column with a unit coefficient is already unit self-overlap, so the constructor leaves its
//!   coefficient exactly alone: **an uncontracted basis run through this file is the same calculation to the last
//!   bit.** That is the gate that makes the rest of them meaningful, and it is checked with `to_bits` rather than a
//!   tolerance.
//!
//! ## What this file does not do
//!
//! It does not read a basis set: [`crate::basis`] does. It does not know about nuclei, or electrons, or how many
//! functions are too many: [`solve`] asserts the cap the dense machinery already has (`MAX_FUNCTIONS`), and
//! [`placement`] reports how many functions a placement needs rather than truncating — the same rule the reader
//! follows for a shell it cannot hold.

use helicity_dmath::{fabs, fmax, sqrt};

use crate::basis::Basis;
use crate::gaussian::{eri, kinetic, nuclear, nuclear_centre_derivative, overlap, Primitive};
use crate::gaussian_rhf::{
    roothaan, roothaan_polarized, roothaan_polarized_explicit,
    roothaan_polarized_explicit_with_beta, Integrals, Reference, Solution,
};
use crate::rhf::{jacobi, orthonormaliser, solve_generalised, Matrix, MAX_FUNCTIONS};

/// The most primitives one function may be built from.
///
/// It is the reader's own cap ([`crate::basis::MAX_PRIMITIVES`]) rather than a second number, so that anything
/// [`crate::basis`] accepts is a function this file can hold.
pub const MAX_CONTRACTED: usize = crate::basis::MAX_PRIMITIVES;

/// The widest shell this file will turn into functions, in Cartesian components: one `s` or three `p`.
const MAX_COMPONENTS: usize = 10;

/// One contracted basis function, normalised to unit self-overlap.
#[derive(Clone, Copy, Debug)]
pub struct Function {
    primitives: [Primitive; MAX_CONTRACTED],
    coefficients: [f64; MAX_CONTRACTED],
    count: usize,
}

impl Function {
    /// The contraction of `primitives` with `coefficients`, normalised so that its self-overlap is 1.
    ///
    /// The primitives are taken to be normalised already, which is [`Primitive::norm`]'s convention and the basis
    /// set's.
    ///
    /// # Panics
    ///
    /// If the two lists differ in length, are empty, or are longer than [`MAX_CONTRACTED`]; if a coefficient is not
    /// finite; or if the coefficients are all zero, in which case the function is nothing and has no normalisation.
    /// An exponent that is not positive is not caught here — [`crate::gaussian`] would return a non-finite
    /// integral for it, and [`crate::basis`] has already refused it at the boundary where a file comes in.
    pub fn new(primitives: &[Primitive], coefficients: &[f64]) -> Self {
        let count = primitives.len();
        assert_eq!(count, coefficients.len(), "primitives and coefficients");
        assert!(
            (1..=MAX_CONTRACTED).contains(&count),
            "a function of {} primitives",
            count
        );
        for &c in coefficients {
            assert!(c.is_finite(), "a coefficient of {}", c);
        }

        let mut raw = 0.0;
        for a in 0..count {
            for b in 0..count {
                raw += coefficients[a] * coefficients[b] * overlap(&primitives[a], &primitives[b]);
            }
        }
        assert!(
            raw > 0.0,
            "a function whose self-overlap is {} has no normalisation",
            raw
        );

        // A normalised primitive *is* unit self-overlap, by the definition of `Primitive::norm`; `raw` above is
        // that 1 with the float dust of its own `pow` calls on it. Rescaling by the dust would make the
        // one-primitive case differ from the primitive path in the last bits for no physical reason, so the
        // no-op contraction is left exactly alone — and the bit-for-bit gate is exact because of it.
        let scale = if count == 1 && coefficients[0] == 1.0 {
            1.0
        } else {
            1.0 / sqrt(raw)
        };
        let mut this = Self {
            primitives: [Primitive::s([0.0; 3], 0.0); MAX_CONTRACTED],
            coefficients: [0.0; MAX_CONTRACTED],
            count,
        };
        for a in 0..count {
            this.primitives[a] = primitives[a];
            this.coefficients[a] = coefficients[a] * scale;
        }
        this
    }

    /// How many primitives the function is a sum of.
    pub fn count(&self) -> usize {
        self.count
    }

    /// The primitive at `k`.
    pub fn primitive(&self, k: usize) -> &Primitive {
        &self.primitives[k]
    }

    /// The normalised coefficient of the primitive at `k`.
    pub fn coefficient(&self, k: usize) -> f64 {
        self.coefficients[k]
    }

    /// The centre the function sits on.
    ///
    /// Every function [`placement`] builds has all of its primitives on one centre, which is what makes a function
    /// differentiable: a contraction straddling two centres would have no single `∂/∂R`, and [`gradient`] refuses
    /// one rather than picking a centre.
    pub fn centre(&self) -> [f64; 3] {
        self.primitives[0].centre
    }

    /// The total angular momentum: `0` for `s`, `1` for `p`.
    pub fn angular(&self) -> u32 {
        self.primitives[0].angular()
    }

    /// `⟨φ|φ⟩`, which the constructor makes 1 and this recomputes.
    pub fn self_overlap(&self) -> f64 {
        let mut acc = 0.0;
        for a in 0..self.count {
            for b in 0..self.count {
                acc += self.coefficients[a]
                    * self.coefficients[b]
                    * overlap(&self.primitives[a], &self.primitives[b]);
            }
        }
        acc
    }
}

/// Why a placement did not fit in the space it was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildError {
    /// The destination holds fewer functions than the element needs: the number it needed.
    TooManyFunctions(usize),
}

impl core::fmt::Display for BuildError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::TooManyFunctions(needed) => {
                write!(f, "the element needs {} functions", needed)
            }
        }
    }
}

/// Place `element` at `centre`, writing its functions into `out`; returns how many were written.
///
/// The order is the file's: shells in order, and within a shell the columns in order, with a `p` column expanded
/// into its three Cartesian components. An `s` column is one function; that is the only special case, and it is
/// special only because the other one is three.
///
/// A destination too small for the element is refused with the size it needed, never truncated: a basis with a
/// silently missing function is a smaller basis, and the error would show up as a wrong energy rather than as a
/// refusal.
pub fn placement(
    centre: [f64; 3],
    element: &Basis,
    out: &mut [Function],
) -> Result<usize, BuildError> {
    let needed = element.functions();
    if out.len() < needed {
        return Err(BuildError::TooManyFunctions(needed));
    }

    let mut written = 0;
    for shell in element.shells() {
        let primitives = shell.primitives();
        let mut exponents = [0.0; MAX_CONTRACTED];
        for (k, slot) in exponents.iter_mut().enumerate().take(primitives) {
            *slot = shell.exponent(k);
        }

        for column in 0..shell.columns() {
            let mut coefficients = [0.0; MAX_CONTRACTED];
            for (k, slot) in coefficients.iter_mut().enumerate().take(primitives) {
                *slot = shell.coefficient(column, k);
            }
            let components = shell.cartesians(column);
            let angular = shell.angular(column);
            assert!(components <= MAX_COMPONENTS, "{} components", components);
            for axis in 0..components {
                let mut terms = [Primitive::s(centre, 0.0); MAX_CONTRACTED];
                for k in 0..primitives {
                    // Which Cartesian function `axis` is, and how many there should be, is
                    // `gaussian`'s answer and not this loop's: one place fixes the order, so a `d` shell cannot
                    // be built in an order the integrals were not gated in.
                    terms[k] = Primitive::component(centre, exponents[k], angular, axis);
                }
                out[written] = Function::new(&terms[..primitives], &coefficients[..primitives]);
                written += 1;
            }
        }
    }
    Ok(written)
}

/// Every integral the closed-shell loop needs, in the contracted basis.
///
/// The sums are the whole content: `⟨φ_p|Ô|φ_q⟩ = Σ_ab c_pa c_qb ⟨g_a|Ô|g_b⟩`, and the two-electron integral
/// carries four such sums. If every function is one primitive with a unit coefficient, each sum has one term and
/// is the primitive integral exactly — which is what makes the bit-for-bit gate possible.
#[allow(clippy::needless_range_loop)] // the indices are matrix and tensor positions, not iterator positions
pub(crate) fn assemble(functions: &[Function], nuclei: &[([f64; 3], f64)]) -> Integrals {
    assemble_with_screen(functions, nuclei, true, None, None).0
}

/// Caller-owned one-electron cache for successive contracted gradient evaluations.
///
/// An S/T entry is reusable only when both ordered contractions match bit-for-bit.
/// A V entry additionally requires the entire ordered nuclear configuration to match.
/// Moving a nucleus invalidates V even for basis functions on a fixed atom. No ERI,
/// density or derivative is cached, and no tolerance is used to identify geometry.
pub struct GradientCache {
    functions: [Option<Function>; MAX_FUNCTIONS],
    nuclei: [([f64; 3], f64); MAX_FUNCTIONS],
    nucleus_count: Option<usize>,
    s: Matrix,
    t: Matrix,
    v: Matrix,
    #[cfg(test)]
    hits: [usize; 2],
}

impl Default for GradientCache {
    fn default() -> Self {
        Self {
            functions: core::array::from_fn(|_| None),
            nuclei: [([0.0; 3], 0.0); MAX_FUNCTIONS],
            nucleus_count: None,
            s: [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS],
            t: [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS],
            v: [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS],
            #[cfg(test)]
            hits: [0; 2],
        }
    }
}

fn same_position(a: [f64; 3], b: [f64; 3]) -> bool {
    a.map(f64::to_bits) == b.map(f64::to_bits)
}

fn same_function(a: &Function, b: &Function) -> bool {
    a.count == b.count
        && (0..a.count).all(|i| {
            let (p, q) = (a.primitives[i], b.primitives[i]);
            a.coefficients[i].to_bits() == b.coefficients[i].to_bits()
                && p.alpha.to_bits() == q.alpha.to_bits()
                && (p.i, p.j, p.k) == (q.i, q.j, q.k)
                && same_position(p.centre, q.centre)
        })
}

impl GradientCache {
    /// Evaluate [`gradient`], reusing eligible one-electron entries from the preceding call.
    ///
    /// # Panics
    /// The same input requirements as [`gradient`] apply.
    pub fn gradient(
        &mut self,
        functions: &[Function],
        nuclei: &[([f64; 3], f64)],
        electrons: usize,
        iterations: usize,
        out: &mut [[f64; 3]],
    ) -> Solution {
        gradient_impl(functions, nuclei, electrons, iterations, out, Some(self))
    }
}

// A pair density has a definite reflection parity when its primitives lie on the
// coordinate plane and share parity there. The Coulomb bilinear form preserves
// each reflection sector, so its Schwarz bound between opposite sectors is zero.
// Within a sector the ordinary norm product is not small enough to screen water;
// do not approximate it or infer exact zeros from rounded Coulomb norms.
fn reflection(function: &Function) -> (u8, u8) {
    let first = function.primitives[0];
    let parity = |p: Primitive| ((p.i & 1) | ((p.j & 1) << 1) | ((p.k & 1) << 2)) as u8;
    let odd = parity(first);
    let mut known = 0b111;
    for &p in &function.primitives[..function.count] {
        if !(p.alpha > 0.0 && p.alpha.is_finite() && p.centre.iter().all(|x| x.is_finite())) {
            return (0, 0);
        }
        known &= !(parity(p) ^ odd);
        for axis in 0..3 {
            if p.centre[axis] != 0.0 {
                known &= !(1 << axis);
            }
        }
    }
    (known, odd)
}

#[allow(clippy::needless_range_loop)] // matrix and tensor indices
fn assemble_with_screen(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    screen: bool,
    mut cache: Option<&mut GradientCache>,
    ecps: Option<&[([f64; 3], crate::ecp::Ecp)]>,
) -> (Integrals, usize) {
    let n = functions.len();

    let mut s = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut t = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut v = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut h = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut unchanged = [false; MAX_FUNCTIONS];
    let mut same_nuclei = false;
    if let Some(previous) = cache.as_deref() {
        for (i, f) in functions.iter().enumerate() {
            unchanged[i] = previous.functions[i]
                .as_ref()
                .is_some_and(|old| same_function(old, f));
        }
        same_nuclei = previous.nucleus_count == Some(nuclei.len())
            && nuclei
                .iter()
                .zip(&previous.nuclei)
                .all(|(&(a, z), &(b, old_z))| {
                    same_position(a, b) && z.to_bits() == old_z.to_bits()
                });
    }
    #[cfg(test)]
    let mut hits = [0; 2];
    for i in 0..n {
        for j in 0..=i {
            let reuse_st = unchanged[i] && unchanged[j];
            let reuse_v = reuse_st && same_nuclei && ecps.is_none();
            let (mut ov, mut tk, mut at) = (0.0, 0.0, 0.0);
            if let Some(previous) = cache.as_deref() {
                if reuse_st {
                    ov = previous.s[i][j];
                    tk = previous.t[i][j];
                }
                if reuse_v {
                    at = previous.v[i][j];
                }
            }
            #[cfg(test)]
            {
                hits[0] += usize::from(reuse_st);
                hits[1] += usize::from(reuse_v);
            }
            if !reuse_v {
                for a in 0..functions[i].count {
                    for b in 0..functions[j].count {
                        let weight = functions[i].coefficients[a] * functions[j].coefficients[b];
                        let (pa, pb) = (&functions[i].primitives[a], &functions[j].primitives[b]);
                        if !reuse_st {
                            ov += weight * overlap(pa, pb);
                            tk += weight * kinetic(pa, pb);
                        }
                        // Do not regroup attractions by nucleus: that would change the summation bits.
                        for &(centre, charge) in nuclei {
                            at += weight * nuclear(pa, pb, charge, centre);
                        }
                        if let Some(ecps) = ecps {
                            for &(centre, ecp) in ecps {
                                at += weight * crate::ecp::matrix_element(pa, pb, &ecp, centre);
                            }
                        }
                    }
                }
            }
            s[i][j] = ov;
            s[j][i] = ov;
            t[i][j] = tk;
            t[j][i] = tk;
            v[i][j] = at;
            v[j][i] = at;
            h[i][j] = tk + at;
            h[j][i] = tk + at;
        }
    }

    if let Some(previous) = cache.as_mut() {
        for (i, slot) in previous.functions.iter_mut().enumerate() {
            *slot = functions.get(i).copied();
        }
        previous.nucleus_count = None;
        if let Some(slots) = previous.nuclei.get_mut(..nuclei.len()) {
            slots.copy_from_slice(nuclei);
            previous.nucleus_count = Some(nuclei.len());
        }
        previous.s = s;
        previous.t = t;
        previous.v = v;
        #[cfg(test)]
        {
            previous.hits = hits;
        }
    }

    #[cfg(test)]
    crate::gaussian_rhf::rebuild_trace::one_electron();

    let mut nuclear_repulsion = 0.0;
    for a in 0..nuclei.len() {
        for b in 0..a {
            let mut distance2 = 0.0;
            for axis in 0..3 {
                let delta = nuclei[a].0[axis] - nuclei[b].0[axis];
                distance2 += delta * delta;
            }
            nuclear_repulsion += nuclei[a].1 * nuclei[b].1 / helicity_dmath::sqrt(distance2);
        }
    }

    let mut signatures = [(0, 0); MAX_FUNCTIONS];
    if screen {
        for (slot, function) in signatures.iter_mut().zip(functions) {
            *slot = reflection(function);
        }
    }
    let mut skipped = 0;
    // `zeroed_box`, not `Box::new([0.0; …])`: the array literal is a 39 MB stack temporary at the
    // sixty-six-function bound, and the stack is where test threads go to die. Zeroed-on-heap is the
    // same zeros without the trip through the stack.
    let mut tensor: alloc::boxed::Box<crate::rhf::Eri> = crate::rhf::zeroed_box();
    for i in 0..n {
        for j in 0..=i {
            for k in 0..n {
                for l in 0..=k {
                    let (a_mask, a_odd) = signatures[i];
                    let (b_mask, b_odd) = signatures[j];
                    let (c_mask, c_odd) = signatures[k];
                    let (d_mask, d_odd) = signatures[l];
                    if a_mask & b_mask & c_mask & d_mask & (a_odd ^ b_odd ^ c_odd ^ d_odd) != 0 {
                        skipped += 1;
                        continue;
                    }
                    let mut value = 0.0;
                    for a in 0..functions[i].count {
                        for b in 0..functions[j].count {
                            for c in 0..functions[k].count {
                                for d in 0..functions[l].count {
                                    let weight = functions[i].coefficients[a]
                                        * functions[j].coefficients[b]
                                        * functions[k].coefficients[c]
                                        * functions[l].coefficients[d];
                                    value += weight
                                        * eri(
                                            &functions[i].primitives[a],
                                            &functions[j].primitives[b],
                                            &functions[k].primitives[c],
                                            &functions[l].primitives[d],
                                        );
                                }
                            }
                        }
                    }
                    let (row, column) =
                        (crate::rhf::pair_index(i, j), crate::rhf::pair_index(k, l));
                    tensor[row][column] = value;
                    tensor[column][row] = value;
                }
            }
        }
    }

    #[cfg(test)]
    crate::gaussian_rhf::rebuild_trace::eri();

    (
        Integrals {
            s,
            t,
            v,
            h,
            eri: tensor,
            nuclear: nuclear_repulsion,
            n,
        },
        skipped,
    )
}

/// A molecule's electric dipole moment, and the two halves it is built from.
///
/// The halves are kept apart because the moment is their *sum*: each moves when the origin does, and only a
/// neutral molecule's total is independent of it — which is the gate
/// [`the_dipole_of_a_neutral_molecule_does_not_depend_on_the_origin`] carries.
///
/// The unit is `e·a₀`, which is what an all-electron Gaussian calculation produces. Converting it to a debye is a
/// units question, and this crate has no units table; the conversion belongs where the number is shown, with its
/// source beside it, not typed into a kernel.
#[derive(Clone, Copy, Debug)]
pub struct Dipole {
    /// `−2 Σ_i ⟨φ_i|r|φ_i⟩` over the occupied orbitals.
    pub electronic: [f64; 3],
    /// `Σ_A Z_A R_A`.
    pub nuclear: [f64; 3],
    /// Their sum.
    pub moment: [f64; 3],
}

impl Dipole {
    /// `|moment|`, which is the number a table quotes.
    pub fn magnitude(&self) -> f64 {
        let [x, y, z] = self.moment;
        helicity_dmath::sqrt(x * x + y * y + z * z)
    }
}

/// One coordinate's moment matrix, `D_k[p][q] = ⟨φ_p|r_k|φ_q⟩`.
///
/// The sums are the same shape as [`assemble`]'s: a primitive pair contributes its own dipole integral weighted by
/// the two contraction coefficients.
pub(crate) fn moment_matrix(functions: &[Function], axis: usize) -> Matrix {
    let n = functions.len();
    let mut d = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for p in 0..n {
        for q in 0..=p {
            let mut value = 0.0;
            for a in 0..functions[p].count {
                for b in 0..functions[q].count {
                    let weight = functions[p].coefficients[a] * functions[q].coefficients[b];
                    let primitive = crate::gaussian::dipole(
                        &functions[p].primitives[a],
                        &functions[q].primitives[b],
                    )[axis];
                    value += weight * primitive;
                }
            }
            d[p][q] = value;
            d[q][p] = value;
        }
    }
    d
}

/// The primitives of `function` differentiated with respect to its own centre along `axis`.
///
/// The whole of the analytic derivative is one identity rather than a formula per integral. For a normalised
/// Cartesian Gaussian `g = N x^i y^j z^k exp(−α|r−A|²)` on centre `A`, differentiating with respect to `A_x` is
/// `−∂/∂x`, so
///
/// ```text
/// ∂g/∂A_x = −i (N_a/N_{a−1x}) g_{a−1x} + 2α (N_a/N_{a+1x}) g_{a+1x}
/// ```
///
/// — the same Gaussian with the power on `x` raised, plus, when that power was not zero, the one with it lowered.
/// The normalisation ratios follow from [`normalisation`](crate::gaussian::normalisation) and are
/// `N_a/N_{a+1} = √(2i+1)/(2√α)` and `N_a/N_{a−1} = 2√α/√(2i−1)`.
///
/// Two consequences worth having: the derivative of *every* integral in this file — overlap, kinetic, nuclear,
/// electron repulsion — is a short linear combination of the same integral with the bra shifted, so no new integral
/// code exists to be wrong; and the identity is checkable against a difference quotient of the energy, which is what
/// the gates do.
///
/// # Panics
///
/// If a primitive's power on `axis` is already [`MAX_L`](crate::gaussian) — the raised function would not fit the
/// tables this crate carries — or if the coefficient would need a normalisation ratio the crate has no constant
/// for.
fn derivative_terms(
    function: &Function,
    axis: usize,
) -> ([(f64, Primitive); 2 * MAX_CONTRACTED], usize) {
    let mut out = [(0.0, Primitive::s([0.0; 3], 1.0)); 2 * MAX_CONTRACTED];
    let mut count = 0;
    for k in 0..function.count() {
        let p = *function.primitive(k);
        let c = function.coefficient(k);
        let power = [p.i, p.j, p.k][axis];
        assert!(
            power < 6,
            "differentiating a power of {power} on axis {axis} needs a table this crate does not carry"
        );
        let root = sqrt(p.alpha);
        let plus = 2.0 * p.alpha * sqrt((2 * power + 1) as f64) / (2.0 * root);
        let mut raised = p;
        match axis {
            0 => raised.i += 1,
            1 => raised.j += 1,
            _ => raised.k += 1,
        }
        out[count] = (c * plus, raised);
        count += 1;
        if power > 0 {
            let minus = -(power as f64) * (2.0 * root / sqrt((2 * power - 1) as f64));
            let mut lowered = p;
            match axis {
                0 => lowered.i -= 1,
                1 => lowered.j -= 1,
                _ => lowered.k -= 1,
            }
            out[count] = (c * minus, lowered);
            count += 1;
        }
    }
    (out, count)
}

/// The analytic gradient of the closed-shell energy with respect to each nucleus, in Ha/bohr.
///
/// One Roothaan loop, then every term of
///
/// ```text
/// ∂E/∂A_x = 2 Σ_{p∈A} Σ_q     P_pq ⟨∂_A φ_p|h|φ_q⟩             the basis derivative, one electron
///         + 2 Σ_{p∈A} Σ_{qrs} P_pq P_rs (∂_A p q|r s)           the basis derivative, Coulomb
///         + 2 Σ_{p∈A} Σ_{qrs} P_pq P_rs (−½)(∂_A p r|q s)       the basis derivative, exchange
///         + Σ_pq P_pq ∂_C ⟨φ_p|1/|r−R_A||φ_q⟩  at C = R_A      Hellmann–Feynman: the operator moves too
///         − Tr(W Ṡ)     with W_pq = 2 Σ_i ε_i C_pi C_qi         Pulay: the metric moves with the basis
///         − Σ_{B≠A} Z_A Z_B (A_x − B_x)/|A−B|³                 the nuclear repulsion
/// ```
///
/// The factors of two are the same statement each time: a matrix element differentiated on centre `A` appears once
/// with `p` on `A` and once with `q` on `A`, and the density is symmetric, so the unrestricted sum over `P_pq` is
/// twice the restricted one. The Coulomb term carries `½ × 4` for the same reason — the repulsion integral depends on
/// all four centres — and the exchange term carries `½` from its own coefficient in the energy.
///
/// The last two lines before the repulsion are the ones a gradient is usually missing. `∂/∂A` of the nuclear
/// attraction is *two* integrals, not one: the function moves, and so does the point it is attracted to. And a
/// converged reference's orbitals are stationary only at fixed geometry; the basis moves, so
/// `dE/dR = ∂E/∂R|_P − Tr(W Ṡ)` with a term that a frozen-density difference quotient cannot see by construction.
/// Measured on water the first is worth 0.06 Ha/bohr and the second 0.31 — see the tests for how each was found.
///
/// The solution is returned rather than the energy alone so a caller can refuse an unconverged reference: a
/// gradient of an unconverged SCF is a number about the iteration, not about the molecule.
///
/// # Panics
///
/// For the same reasons [`solve`] does; if a function's primitives do not share one centre; if a function's centre
/// is not one of `nuclei`; or if `out` is shorter than `nuclei`.
pub fn gradient(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
    iterations: usize,
    out: &mut [[f64; 3]],
) -> Solution {
    gradient_impl(functions, nuclei, electrons, iterations, out, None)
}

/// The unrestricted twin of [`gradient`]: same analytic derivative core, the density and the metric weight
/// built from **both** spins' orbitals — `P = P_α + P_β`, one electron per occupied orbital, and the
/// `Tr(W Ṡ)` term summed over each spin's own orbital energies. This is the instrument the open-shell
/// molecule's curvature needs: O₂'s triplet has no closed-shell reference to differentiate, and an energy
/// difference quotient is hopeless at the settle floor (`3ε/h²` with ε ≈ 1e−8 buries any step that still
/// resolves a diatomic's force constant).
///
/// # Panics
///
/// As [`solve_molecule_spin_polarized`]; plus if `out` is shorter than `nuclei`.
#[allow(clippy::needless_range_loop)]
pub fn gradient_polarized(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    n_alpha: usize,
    n_beta: usize,
    iterations: usize,
    out: &mut [[f64; 3]],
) -> Solution {
    assert!(
        out.len() >= nuclei.len(),
        "{} nuclei and {} gradient slots",
        nuclei.len(),
        out.len()
    );
    let integrals = assemble_with_screen(functions, nuclei, true, None, None).0;
    let seed = superposed_atomic_density(functions, nuclei);
    let (reference, coefficients_beta, eigenvalues_beta) = roothaan_polarized_explicit_with_beta(
        &integrals,
        n_alpha,
        n_beta,
        iterations,
        seed.as_ref(),
    );
    let solution = reference.solution;
    let n = functions.len();
    let coefficients = &reference.coefficients;

    let mut density = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut density_alpha = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut density_beta = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut weighted = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for p in 0..n {
        for q in 0..n {
            let mut alpha = 0.0;
            let mut weight_alpha = 0.0;
            for i in 0..n_alpha {
                alpha += coefficients[p][i] * coefficients[q][i];
                weight_alpha += solution.eigenvalues[i] * coefficients[p][i] * coefficients[q][i];
            }
            let mut beta = 0.0;
            let mut weight_beta = 0.0;
            for i in 0..n_beta {
                beta += coefficients_beta[p][i] * coefficients_beta[q][i];
                weight_beta +=
                    eigenvalues_beta[i] * coefficients_beta[p][i] * coefficients_beta[q][i];
            }
            density_alpha[p][q] = alpha;
            density_beta[p][q] = beta;
            density[p][q] = alpha + beta;
            weighted[p][q] = weight_alpha + weight_beta;
        }
    }

    gradient_from_density(
        functions,
        nuclei,
        &density,
        Some((&density_alpha, &density_beta)),
        &weighted,
        solution,
        out,
    )
}

fn gradient_impl(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
    iterations: usize,
    out: &mut [[f64; 3]],
    cache: Option<&mut GradientCache>,
) -> Solution {
    let integrals = assemble_with_screen(functions, nuclei, true, cache, None).0;
    gradient_from_integrals(functions, nuclei, electrons, iterations, out, &integrals)
}

fn gradient_from_integrals(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
    iterations: usize,
    out: &mut [[f64; 3]],
    integrals: &Integrals,
) -> Solution {
    assert!(
        out.len() >= nuclei.len(),
        "{} nuclei and {} gradient slots",
        nuclei.len(),
        out.len()
    );
    let seed = superposed_atomic_density(functions, nuclei);
    let reference = roothaan(integrals, electrons, iterations, seed.as_ref());
    let solution = reference.solution;
    let n = functions.len();
    let coefficients = &reference.coefficients;

    let mut density = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for p in 0..n {
        for q in 0..n {
            let mut sum = 0.0;
            for i in 0..solution.occupied {
                sum += coefficients[p][i] * coefficients[q][i];
            }
            density[p][q] = 2.0 * sum;
        }
    }

    let mut weighted = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for p in 0..n {
        for q in 0..n {
            let mut sum = 0.0;
            for i in 0..solution.occupied {
                sum += solution.eigenvalues[i] * coefficients[p][i] * coefficients[q][i];
            }
            weighted[p][q] = 2.0 * sum;
        }
    }

    gradient_from_density(functions, nuclei, &density, None, &weighted, solution, out)
}

/// The gradient's derivative core, shared by the closed-shell and unrestricted walks: everything after
/// the density is built. The two densities carry every convention difference there is — the closed shell's
/// `2 C Cᵀ` and its `2 Σ εᵢ C Cᵀ` metric weight, the unrestricted pair's one-electron-per-orbital sums —
/// and the derivative machinery itself reads only the total density and the weighted matrix.
#[allow(clippy::needless_range_loop)]
fn gradient_from_density(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    density: &Matrix,
    exchange: Option<(&Matrix, &Matrix)>,
    weighted: &Matrix,
    solution: Solution,
    out: &mut [[f64; 3]],
) -> Solution {
    let n = functions.len();
    for slot in out.iter_mut().take(nuclei.len()) {
        *slot = [0.0; 3];
    }

    // Which nucleus each function belongs to. Matched by position rather than by index, because a caller is free to
    // hand the nuclei in any order and a function carries no nucleus label.
    let mut owner = [usize::MAX; MAX_FUNCTIONS];
    for p in 0..n {
        let centre = functions[p].centre();
        for k in 0..functions[p].count() {
            assert!(
                functions[p].primitive(k).centre == centre,
                "a contraction with primitives on two centres has no single gradient"
            );
        }
        let mut best = usize::MAX;
        let mut best_distance = f64::INFINITY;
        for (a, &(position, _)) in nuclei.iter().enumerate() {
            let mut squared = 0.0;
            for axis in 0..3 {
                let delta = centre[axis] - position[axis];
                squared += delta * delta;
            }
            if squared < best_distance {
                best_distance = squared;
                best = a;
            }
        }
        assert!(
            best_distance < 1e-16,
            "a function sits at a position that is not a nucleus"
        );
        owner[p] = best;
    }

    for p in 0..n {
        let a = owner[p];
        for axis in 0..3 {
            let (terms, count) = derivative_terms(&functions[p], axis);

            let mut one_electron = 0.0;
            let mut two_electron = 0.0;
            for q in 0..n {
                let q_count = functions[q].count();
                let mut h = 0.0;
                for &(coefficient, shifted) in terms.iter().take(count) {
                    for b in 0..q_count {
                        let other = functions[q].primitive(b);
                        let mut attraction = 0.0;
                        for &(position, charge) in nuclei {
                            attraction += nuclear(&shifted, other, charge, position);
                        }
                        h += coefficient
                            * functions[q].coefficient(b)
                            * (kinetic(&shifted, other) + attraction);
                    }
                }
                one_electron += density[p][q] * h;

                let mut coulomb = 0.0;
                for r in 0..n {
                    for s in 0..n {
                        let weight = density[r][s];
                        if weight == 0.0 {
                            continue;
                        }
                        let mut integral = 0.0;
                        for &(coefficient, shifted) in terms.iter().take(count) {
                            for b in 0..q_count {
                                for e in 0..functions[r].count() {
                                    for f in 0..functions[s].count() {
                                        integral += coefficient
                                            * functions[q].coefficient(b)
                                            * functions[r].coefficient(e)
                                            * functions[s].coefficient(f)
                                            * eri(
                                                &shifted,
                                                functions[q].primitive(b),
                                                functions[r].primitive(e),
                                                functions[s].primitive(f),
                                            );
                                    }
                                }
                            }
                        }
                        coulomb += weight * integral;
                    }
                }
                two_electron += density[p][q] * coulomb;

                // The exchange half. The energy is `½ Σ P P [(pq|rs) − ½(pr|qs)]`, so the second family of
                // derivatives carries a −½ and the ket arrives with its indices swapped: `(∂p r|q s)`, not
                // `(∂p q|r s)`. It is not a small correction — at a symmetric geometry it is the whole of what is
                // left after the Coulomb part cancels.
                //
                // Both weights come from the *same* density, and which density that is depends on the reference:
                // the closed shell's exchange is `−¼ Σ P P (pr|qs)` with P the total, so one contraction with the
                // total in both slots (the `None` arm — the water/CO/CO₂/CH₄-verified path) is the whole story.
                // The unrestricted exchange is `−½ Σ_σ Σ P_σ P_σ (pr|qs)` — same-spin densities in both slots —
                // and a total-density contraction would smuggle in the α/β cross terms, which are Coulomb and
                // already counted. O₂'s triplet: the per-spin path is the difference between the pinned
                // 1.3205 Ha/bohr² and a force constant 17 % too soft.
                match exchange {
                    None => {
                        let mut exchange = 0.0;
                        for r in 0..n {
                            for s in 0..n {
                                let weight = density[r][s];
                                if weight == 0.0 {
                                    continue;
                                }
                                exchange += weight
                                    * exchange_integral(functions, terms, count, q, q_count, r, s);
                            }
                        }
                        two_electron -= 0.5 * density[p][q] * exchange;
                    }
                    Some((alpha, beta)) => {
                        let mut exchange = 0.0;
                        for r in 0..n {
                            for s in 0..n {
                                let weight = alpha[r][s];
                                if weight == 0.0 {
                                    continue;
                                }
                                exchange += weight
                                    * exchange_integral(functions, terms, count, q, q_count, r, s);
                            }
                        }
                        two_electron -= alpha[p][q] * exchange;
                        let mut exchange = 0.0;
                        for r in 0..n {
                            for s in 0..n {
                                let weight = beta[r][s];
                                if weight == 0.0 {
                                    continue;
                                }
                                exchange += weight
                                    * exchange_integral(functions, terms, count, q, q_count, r, s);
                            }
                        }
                        two_electron -= beta[p][q] * exchange;
                    }
                }
            }
            out[a][axis] += 2.0 * (one_electron + two_electron);
        }
    }

    // The basis moves, so the metric moves, and the orbitals are not free to ignore it. Differentiating the
    // orthonormality condition `CᵀSC = 1` turns the orbital response into `Σ_i ε_i C_iᵀ Ṡ C_i`, which is why a
    // gradient of a *converged* reference still carries a density-weighted derivative of the overlap:
    //
    //     dE/dR = ∂E/∂R|_P − Tr(W Ṡ),   W_pq = 2 Σ_i ε_i C_pi C_qi.
    //
    // This is the term a frozen-density difference quotient cannot see — it is zero by construction there — and it is
    // the one this file was missing. At water's geometry it is 0.31 Ha/bohr on an oxygen component whose whole
    // gradient is 0.06, so it is not a correction, it is the force.
    for p in 0..n {
        let a = owner[p];
        for axis in 0..3 {
            let (terms, count) = derivative_terms(&functions[p], axis);
            let mut overlap_derivative = 0.0;
            for (q, &weight) in weighted[p].iter().enumerate().take(n) {
                let mut value = 0.0;
                for &(coefficient, shifted) in terms.iter().take(count) {
                    for b in 0..functions[q].count() {
                        value += coefficient
                            * functions[q].coefficient(b)
                            * overlap(&shifted, functions[q].primitive(b));
                    }
                }
                overlap_derivative += weight * value;
            }
            out[a][axis] -= 2.0 * overlap_derivative;
        }
    }

    // The nucleus is part of the operator as well as the geometry: `∂V/∂R_A` moves the point the charge cloud is
    // attracted to, and that term is the Hellmann–Feynman force. It is `−Σ pq P_pq ∂_C V_pq` with `C = A`, which is
    // a different integral from the basis derivative above and the one a gradient is most often missing.
    for a in 0..nuclei.len() {
        for p in 0..n {
            for q in 0..n {
                for b in 0..functions[q].count() {
                    let other = functions[q].primitive(b);
                    for axis in 0..3 {
                        let mut value = 0.0;
                        for e in 0..functions[p].count() {
                            value += functions[p].coefficient(e)
                                * nuclear_centre_derivative(
                                    functions[p].primitive(e),
                                    other,
                                    nuclei[a].1,
                                    nuclei[a].0,
                                    axis,
                                );
                        }
                        out[a][axis] += density[p][q] * functions[q].coefficient(b) * value;
                    }
                }
            }
        }
    }

    for a in 0..nuclei.len() {
        for b in 0..nuclei.len() {
            if a == b {
                continue;
            }
            let mut squared = 0.0;
            for axis in 0..3 {
                let delta = nuclei[a].0[axis] - nuclei[b].0[axis];
                squared += delta * delta;
            }
            let inverse_cube = 1.0 / (squared * sqrt(squared));
            for axis in 0..3 {
                out[a][axis] -= nuclei[a].1
                    * nuclei[b].1
                    * (nuclei[a].0[axis] - nuclei[b].0[axis])
                    * inverse_cube;
            }
        }
    }

    solution
}
/// One exchange-family derivative integral, the inner contraction the exchange half repeats per density:
/// the derivative sits on the bra's moving function, the ket's indices arrive swapped, `(∂p r|q s)`.
#[allow(clippy::too_many_arguments)]
fn exchange_integral(
    functions: &[Function],
    terms: [(f64, Primitive); 2 * MAX_CONTRACTED],
    count: usize,
    q: usize,
    q_count: usize,
    r: usize,
    s: usize,
) -> f64 {
    let mut integral = 0.0;
    for &(coefficient, shifted) in terms.iter().take(count) {
        for e in 0..functions[r].count() {
            for b in 0..q_count {
                for f in 0..functions[s].count() {
                    integral += coefficient
                        * functions[r].coefficient(e)
                        * functions[q].coefficient(b)
                        * functions[s].coefficient(f)
                        * eri(
                            &shifted,
                            functions[r].primitive(e),
                            functions[q].primitive(b),
                            functions[s].primitive(f),
                        );
                }
            }
        }
    }
    integral
}

/// The superposed-atomic-density guess, each atom carrying its **Hund-rule occupation**.
///
/// Every discovered root-failure this surface has produced traced back to its starting density: from the
/// core-Hamiltonian guess (or from superposed *closed-shell* atomic densities, whose 2p pair sits anisotropically
/// in one Cartesian direction) the stretched-N₂ walk converges honestly into the charge-localised basin 0.73 Ha
/// above the covalent root, and no damping schedule or DIIS variant moves it. What moves it is the seed every
/// production code in this family uses — the isolated atoms' densities with their open shells filled singly and
/// spherically (nitrogen: 1s² 2s² 2p¹x 2p¹y 2p¹z). Built here per nucleus: the atom's own placed functions, its
/// core Hamiltonian, ascending eigenvalues, electrons filled two per level but **one per member of a degenerate
/// group before any is doubled**. Returns `None` when a function's centre matches no nucleus, and the caller
/// falls back to the core guess.
///
/// The occupation fill is deterministic: groups are compared at 1e−8 on the core eigenvalues, which separates
/// every shell of a first-row atom in any symmetry-complete basis (the Cartesian p trio is degenerate to ~1e−14
/// by the atom's own symmetry) while keeping distinct shells distinct.
pub(crate) fn superposed_atomic_density(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
) -> Option<Matrix> {
    let mut density: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut claimed = 0usize;
    for &(centre, charge) in nuclei {
        let mut subset = [Function::new(&[Primitive::s([0.0; 3], 1.0)], &[1.0]); MAX_FUNCTIONS];
        let mut slots = [0usize; MAX_FUNCTIONS];
        let mut m = 0usize;
        for (index, function) in functions.iter().enumerate() {
            if function.primitive(0).centre == centre {
                subset[m] = *function;
                slots[m] = index;
                m += 1;
            }
        }
        claimed += m;
        if m == 0 {
            return None;
        }
        // One-electron matrices only, built the same way `assemble_with_screen` builds its rows: the seed never
        // touches the two-electron tensor, and building one per nucleus would put a quarter-megabyte ERI on the
        // caller's stack — inside gradient and field walks that are already deep.
        let mut s = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        let mut h = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        for i in 0..m {
            for j in 0..=i {
                let mut ov = 0.0;
                let mut tk = 0.0;
                let mut at = 0.0;
                for a in 0..subset[i].count {
                    for b in 0..subset[j].count {
                        let weight = subset[i].coefficients[a] * subset[j].coefficients[b];
                        let (pa, pb) = (&subset[i].primitives[a], &subset[j].primitives[b]);
                        ov += weight * overlap(pa, pb);
                        tk += weight * kinetic(pa, pb);
                        at += weight * nuclear(pa, pb, charge, centre);
                    }
                }
                s[i][j] = ov;
                s[j][i] = ov;
                h[i][j] = tk + at;
                h[j][i] = tk + at;
            }
        }
        let x = orthonormaliser(&s, m);
        let (eps, c) = solve_generalised(&h, &x, m);
        // Ascending, with the permutation carried so the columns follow: the Hund fill walks the
        // shells from the bottom, and jacobi's eigenvalues come out in sweep order, not energy order.
        let mut order = [0usize; MAX_FUNCTIONS];
        for (slot, value) in order.iter_mut().enumerate().take(m) {
            *value = slot;
        }
        for slot in 1..m {
            let mut at = slot;
            while at > 0 && eps[order[at - 1]] > eps[order[at]] {
                order.swap(at - 1, at);
                at -= 1;
            }
        }
        let remaining_start = charge as usize;
        let mut occ = [0.0f64; MAX_FUNCTIONS];
        let mut remaining = remaining_start;
        let mut at = 0usize;
        while at < m && remaining > 0 {
            let mut group = 1usize;
            while at + group < m && fabs(eps[order[at + group]] - eps[order[at]]) < 1e-8 {
                group += 1;
            }
            let singles = if remaining < group { remaining } else { group };
            for slot in order.iter().take(at + singles).skip(at) {
                occ[*slot] += 1.0;
            }
            remaining -= singles;
            let pairs = if remaining < group { remaining } else { group };
            for slot in order.iter().take(at + pairs).skip(at) {
                occ[*slot] += 1.0;
            }
            remaining -= pairs;
            at += group;
        }
        for a in 0..m {
            for b in 0..m {
                let mut acc = 0.0;
                for (o, &weight) in occ.iter().enumerate().take(m) {
                    acc += weight * c[a][o] * c[b][o];
                }
                density[slots[a]][slots[b]] += acc;
            }
        }
    }
    if claimed != functions.len() {
        return None;
    }
    Some(density)
}

/// Run the closed-shell Roothaan loop in a contracted basis.
///
/// # Panics
///
/// If the basis is empty or larger than [`MAX_FUNCTIONS`], if `electrons` is odd or exceeds twice the number of
/// functions, or if the overlap matrix is not positive definite.
pub fn solve(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
    iterations: usize,
) -> Solution {
    assert!(
        functions.len() <= MAX_FUNCTIONS,
        "the contracted surface carries {} functions; {} were asked",
        MAX_FUNCTIONS,
        functions.len()
    );
    let seed = superposed_atomic_density(functions, nuclei);
    roothaan(
        &assemble(functions, nuclei),
        electrons,
        iterations,
        seed.as_ref(),
    )
    .solution
}

/// [`solve`] with the whole reference kept: the coefficients and the packed AO tensor the response
/// instruments ([`tda::singlet_tda`](crate::tda::singlet_tda)) read, not just the solution's numbers.
///
/// # Panics
///
/// As [`solve`].
pub fn solve_reference(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
    iterations: usize,
) -> Reference {
    assert!(
        functions.len() <= MAX_FUNCTIONS,
        "the contracted surface carries {} functions; {} were asked",
        MAX_FUNCTIONS,
        functions.len()
    );
    let seed = superposed_atomic_density(functions, nuclei);
    roothaan(
        &assemble(functions, nuclei),
        electrons,
        iterations,
        seed.as_ref(),
    )
}

/// Every integral [`solve_ecp`] needs, with one-electron attractions carrying the ECP terms.
///
/// `nuclei` charges are the *reduced* charges (`Z − core`) at ECP-carrying centres — see
/// [`crate::ecp`] — and `ecps` lists `(centre, potential)` pairs whose centres should match those nuclei.
/// The nuclear repulsion inside the returned integrals is formed from `nuclei` as given, reduced charges
/// included, which is the convention the reference implementation (PySCF) uses.
pub(crate) fn assemble_ecp(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    ecps: &[([f64; 3], crate::ecp::Ecp)],
) -> Integrals {
    assemble_with_screen(functions, nuclei, true, None, Some(ecps)).0
}

/// Run the closed-shell Roothaan loop in a contracted basis carrying effective core potentials.
///
/// `nuclei` are `(centre, reduced charge)` pairs — at an ECP centre the charge is `Z − core_electrons`, so
/// pass [`crate::ecp::Ecp::reduced_charge`] applied to the atomic number — and `ecps` are the potentials
/// seated at those centres. `electrons` is the valence count (the core electrons are gone).
///
/// # Panics
///
/// As [`solve`], and as [`crate::ecp::matrix_element`] for primitives of degree above three.
pub fn solve_ecp(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    ecps: &[([f64; 3], crate::ecp::Ecp)],
    electrons: usize,
    iterations: usize,
) -> Solution {
    assert!(
        functions.len() <= MAX_FUNCTIONS,
        "the contracted surface carries {} functions; {} were asked",
        MAX_FUNCTIONS,
        functions.len()
    );
    let seed = superposed_atomic_density(functions, nuclei);
    roothaan(
        &assemble_ecp(functions, nuclei, ecps),
        electrons,
        iterations,
        seed.as_ref(),
    )
    .solution
}

/// [`solve_ecp`] with the whole reference kept, as [`solve_reference`] is to [`solve`].
///
/// # Panics
///
/// As [`solve_ecp`].
pub fn solve_reference_ecp(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    ecps: &[([f64; 3], crate::ecp::Ecp)],
    electrons: usize,
    iterations: usize,
) -> Reference {
    assert!(
        functions.len() <= MAX_FUNCTIONS,
        "the contracted surface carries {} functions; {} were asked",
        MAX_FUNCTIONS,
        functions.len()
    );
    let seed = superposed_atomic_density(functions, nuclei);
    roothaan(
        &assemble_ecp(functions, nuclei, ecps),
        electrons,
        iterations,
        seed.as_ref(),
    )
}

/// [`solve_molecule_spin_polarized`] with the whole reference kept — for the closed-shell instruments'
/// refusal paths: handing the triplet's reference to [`tda::singlet_tda`](crate::tda::singlet_tda) must
/// stop loudly, and the test that pins that refusal needs the reference itself.
///
/// # Panics
///
/// As [`solve_molecule_spin_polarized`].
pub fn solve_molecule_spin_polarized_reference(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    n_alpha: usize,
    n_beta: usize,
    iterations: usize,
) -> Reference {
    assert!(
        n_alpha >= n_beta && n_beta >= 1,
        "counts {}α/{}β",
        n_alpha,
        n_beta
    );
    let seed = superposed_atomic_density(functions, nuclei);
    roothaan_polarized_explicit(
        &assemble(functions, nuclei),
        n_alpha,
        n_beta,
        iterations,
        seed.as_ref(),
    )
}

/// The spin-polarized open-shell atom: one nucleus at the origin, the Hund rule.
///
/// Every function must sit at the origin — the atom's nucleus — and `electrons` may be odd; the walk
/// fills each iteration's orbitals ascending and Hund-allocates every exactly degenerate group (see
/// `gaussian_rhf::roothaan_polarized`). This is the proper Hartree–Fock atom — nitrogen solved as the
/// ⁴S determinant 1s²2s²2p¹x↑2p¹y↑2p¹z↑ — which is what the atomization rows are pinned against on
/// both sides of the comparison: PySCF's own unrestricted atom, no occupation overrides.
///
/// # Panics
///
/// If the basis is empty or larger than [`MAX_FUNCTIONS`], if `electrons` exceeds twice the number of
/// functions, or if a function's centre is not the origin.
pub fn solve_atom(
    functions: &[Function],
    charge: f64,
    electrons: usize,
    iterations: usize,
) -> Solution {
    assert!(
        functions.len() <= MAX_FUNCTIONS,
        "the contracted surface carries {} functions; {} were asked",
        MAX_FUNCTIONS,
        functions.len()
    );
    for function in functions {
        assert!(
            function.centre() == [0.0; 3],
            "an atom's functions sit at its nucleus"
        );
    }
    roothaan_polarized(
        &assemble(functions, &[([0.0; 3], charge)]),
        electrons,
        iterations,
    )
    .solution
}

/// The open-shell *molecule*: the same assembled surface [`solve`], walked spin-polarized with **stated**
/// multiplicities — the ground term's `n_alpha`/`n_beta`, held fixed for every iteration (see
/// `gaussian_rhf::roothaan_polarized_explicit` for why a molecule's core Hamiltonian must not be trusted
/// to count: O₂'s core guess orders σg(2p) above the πu pair, and a Hund pass over core groups misses the
/// triplet's 9α/7β).
///
/// # Panics
///
/// If the basis is empty or larger than [`MAX_FUNCTIONS`], if `n_alpha < n_beta` or either count exceeds
/// the number of functions, or if a function's centre is not one of the nuclei.
pub fn solve_molecule_spin_polarized(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    n_alpha: usize,
    n_beta: usize,
    iterations: usize,
) -> Solution {
    assert!(
        n_alpha >= n_beta && n_beta >= 1,
        "counts {}α/{}β",
        n_alpha,
        n_beta
    );
    let seed = superposed_atomic_density(functions, nuclei);
    roothaan_polarized_explicit(
        &assemble(functions, nuclei),
        n_alpha,
        n_beta,
        iterations,
        seed.as_ref(),
    )
    .solution
}

/// A spin-polarised reference with both spin channels kept: alpha in `reference` (its coefficients,
/// orbital energies and packed AO tensor), beta alongside.
///
/// [`solve_molecule_spin_polarized`] returns only the energy, and [`Reference`] alone discards the beta
/// columns — which is precisely why the closed-shell instruments refuse it. An open-shell response
/// instrument needs both channels' orbitals and energies to build its singles space, so the walk's
/// beta output is kept here rather than recomputed or, worse, approximated from alpha.
pub struct PolarizedReference {
    /// The alpha channel: solution (energy, alpha orbital energies), alpha coefficients, the packed
    /// AO ERI tensor, `spin_polarized` set.
    pub reference: Reference,
    /// Beta orbital coefficients, columns in the same layout as the alpha matrix.
    pub beta_coefficients: Matrix,
    /// Beta orbital energies, ascending.
    pub beta_eigenvalues: [f64; MAX_FUNCTIONS],
    /// Held alpha electron count.
    pub n_alpha: usize,
    /// Held beta electron count.
    pub n_beta: usize,
}

/// [`solve_molecule_spin_polarized`] with both spin channels retained — the reference an open-shell
/// response instrument (triplet TDA) consumes.
///
/// # Panics
///
/// For the same reasons [`solve_molecule_spin_polarized`] does.
pub fn solve_molecule_spin_polarized_full(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    n_alpha: usize,
    n_beta: usize,
    iterations: usize,
) -> PolarizedReference {
    assert!(
        n_alpha >= n_beta && n_beta >= 1,
        "counts {}α/{}β",
        n_alpha,
        n_beta
    );
    let seed = superposed_atomic_density(functions, nuclei);
    let (reference, beta_coefficients, beta_eigenvalues) = roothaan_polarized_explicit_with_beta(
        &assemble(functions, nuclei),
        n_alpha,
        n_beta,
        iterations,
        seed.as_ref(),
    );
    PolarizedReference {
        reference,
        beta_coefficients,
        beta_eigenvalues,
        n_alpha,
        n_beta,
    }
}

/// The electric dipole moment of a molecule in a contracted basis, in units of `e·a₀`.
///
/// One Roothaan loop, then `μ_k = −2 Σ_i^occ Σ_pq C_pi C_qi D_k[p][q] + Σ_A Z_A R_{A,k}`, where the density is
/// taken from the occupied columns of the coefficient matrix rather than rebuilt as a matrix first: `2 Σ_i C_pi
/// C_qi` *is* the density, and writing it twice invites the two copies to drift.
///
/// # Panics
///
/// For the same reasons [`solve`] does, and for no others.
/// A reference in a uniform electric field, in atomic units of field (`Ha/(e·a₀)`).
///
/// The perturbation is one term: a charge `−e` in a potential `−F·r` has energy `+F·r`, so the core Hamiltonian gains
/// `F_α ⟨p|x_α|q⟩` — the same moment integrals [`dipole`] already builds — and the nuclei's own energy `−F·Σ Z R`
/// goes into the constant. With that, `E(F) = E(0) − F·μ` and a second difference in `F` is a polarisability, measured
/// twice over: as the curvature of the energy and as the slope of the moment. Two routes to one tensor is the whole
/// reason this exists.
///
/// Nothing else in the SCF changes: the field is a one-electron term, so `roothaan` never learns about it.
///
/// # Panics
///
/// For the same reasons [`solve`] does.
pub fn solve_in_field(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
    iterations: usize,
    field: [f64; 3],
) -> Solution {
    fielded(functions, nuclei, electrons, iterations, field)
        .1
        .solution
}

/// The dipole moment of the reference in a field: the same moment as [`dipole`], on the density the field produced.
pub fn dipole_in_field(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
    iterations: usize,
    field: [f64; 3],
) -> Dipole {
    let (_, reference) = fielded(functions, nuclei, electrons, iterations, field);
    moment(functions, nuclei, &reference)
}

/// The fielded reference, with the integrals it was built from — the field's two terms applied to one assembly.
fn fielded(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
    iterations: usize,
    field: [f64; 3],
) -> (Integrals, Reference) {
    let mut integrals = assemble(functions, nuclei);
    let n = functions.len();
    let mut nuclear = integrals.nuclear;
    for (axis, &strength) in field.iter().enumerate() {
        if strength == 0.0 {
            continue;
        }
        let d = moment_matrix(functions, axis);
        for (p, row) in integrals.h.iter_mut().enumerate().take(n) {
            for (q, value) in row.iter_mut().enumerate().take(n) {
                *value += strength * d[p][q];
            }
        }
        let mut nuclear_moment = 0.0;
        for &(centre, charge) in nuclei {
            nuclear_moment += charge * centre[axis];
        }
        nuclear -= strength * nuclear_moment;
    }
    integrals.nuclear = nuclear;
    let seed = superposed_atomic_density(functions, nuclei);
    let reference = roothaan(&integrals, electrons, iterations, seed.as_ref());
    (integrals, reference)
}

/// The dipole of a converged reference, from its coefficients.
fn moment(functions: &[Function], nuclei: &[([f64; 3], f64)], reference: &Reference) -> Dipole {
    let n = functions.len();
    let occupied = reference.solution.occupied;
    let c = &reference.coefficients;
    let mut electronic = [0.0; 3];
    for (axis, component) in electronic.iter_mut().enumerate() {
        let d = moment_matrix(functions, axis);
        let mut sum = 0.0;
        for p in 0..n {
            for q in 0..n {
                let mut density = 0.0;
                for i in 0..occupied {
                    density += c[p][i] * c[q][i];
                }
                sum += 2.0 * density * d[p][q];
            }
        }
        *component = -sum;
    }
    let mut nuclear = [0.0; 3];
    for &(centre, charge) in nuclei {
        for axis in 0..3 {
            nuclear[axis] += charge * centre[axis];
        }
    }
    Dipole {
        electronic,
        nuclear,
        moment: [
            electronic[0] + nuclear[0],
            electronic[1] + nuclear[1],
            electronic[2] + nuclear[2],
        ],
    }
}

pub fn dipole(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
    iterations: usize,
) -> Dipole {
    let reference = roothaan(&assemble(functions, nuclei), electrons, iterations, None);
    moment(functions, nuclei, &reference)
}

/// The golden ratio's fractional part, which is what makes a section search's intervals shrink by a constant
/// factor per evaluation: `1/φ = (√5 − 1)/2`.
const INVERSE_PHI: f64 = 0.618_033_988_749_894_9;

/// The minimum of `f` on `[lo, hi]`, by golden-section search, to within `tolerance` in the argument.
///
/// A bracketed search rather than a derivative: the energy of an SCF is not differentiable to the accuracy a
/// finite difference would need, and a bracket plus a shrinking interval needs nothing but the ordering of two
/// numbers. `None` if the minimum sits within `tolerance` of an edge, which means the bracket does not contain
/// one — a refusal rather than a quietly wrong answer, because a geometry pushed to the edge of its bracket is
/// the caller's assumption failing, not the solver's.
fn golden(mut f: impl FnMut(f64) -> f64, lo: f64, hi: f64, tolerance: f64) -> Option<(f64, f64)> {
    assert!(hi > lo, "bracket [{}, {}]", lo, hi);
    let (floor, ceiling) = (lo, hi);
    let (mut lo, mut hi) = (lo, hi);
    let mut left = hi - INVERSE_PHI * (hi - lo);
    let mut right = lo + INVERSE_PHI * (hi - lo);
    let (mut f_left, mut f_right) = (f(left), f(right));
    // 200 sections take a bracket of any physical width past 1e−20; the loop leaves on the interval, not the count.
    for _ in 0..200 {
        if f_left < f_right {
            hi = right;
            right = left;
            f_right = f_left;
            left = hi - INVERSE_PHI * (hi - lo);
            f_left = f(left);
        } else {
            lo = left;
            left = right;
            f_left = f_right;
            right = lo + INVERSE_PHI * (hi - lo);
            f_right = f(right);
        }
        if hi - lo < tolerance {
            break;
        }
    }
    let (x, fx) = if f_left < f_right {
        (left, f_left)
    } else {
        (right, f_right)
    };
    // An edge minimum is measured against the bracket it was *given*, not the one it shrank to: a search that
    // ends against `lo` because the surface falls all the way there has not found an interior minimum, it has
    // found the boundary of the caller's assumption.
    let edge = fmax(tolerance, 1e-6 * (ceiling - floor));
    if x - floor < edge || ceiling - x < edge {
        return None;
    }
    Some((x, fx))
}

/// The minimum of a two-parameter energy by **coordinate descent**: minimise one parameter with the other held,
/// then the other, until neither moves by more than `tolerance`.
///
/// This is the smallest thing that finds a molecular geometry and it is the whole of what this rung needs: two
/// parameters, a smooth surface, and no requirement to be clever. It is also the thing a gradient-based optimiser
/// would replace later, and saying so here is better than pretending a bracketed search scales — it does not, and
/// a molecule with fifty internal coordinates would want gradients.
///
/// `range` states where each minimum is expected: `range[i] = [lo, hi]`. A minimum found on an edge is refused —
/// the search returns `None`, in either coordinate, rather than an answer that is really the bracket's boundary.
///
/// The evaluator is `FnMut` and takes the point, so a caller can build whatever geometry it needs; nothing here
/// knows what the parameters mean.
pub fn minimise<const N: usize>(
    mut energy: impl FnMut([f64; N]) -> f64,
    start: [f64; N],
    range: [[f64; 2]; N],
    tolerance: f64,
) -> Option<([f64; N], f64)> {
    let mut at = start;
    let mut value = energy(at);
    // The loop leaves on the movement, not on a count. The count is high because coordinate descent converges
    // *linearly*: a coupled quadratic whose coupling is 1.2 moves its error by a factor of (1.2/2)² ≈ 0.36 per
    // sweep, so reaching 1e−12 from 1 takes about twenty-one sweeps and a cap of twelve stops at 7e−6 — which is
    // what this cap did before a coupled test was written. Two hundred leaves room for a much slower surface and
    // still stops.
    for _ in 0..200 {
        let mut moved = 0.0f64;
        for axis in 0..N {
            // A coordinate the energy does not depend on at all — a symmetric molecule's angle, a translation —
            // has every point as a minimum, and a section search would walk it into the bracket's edge and be
            // refused. It is left where the caller put it, which is the only answer that is not an artefact of
            // the search: a line search along an axis holds every *other* coordinate at the value `at` already has.
            let (lo, hi) = (range[axis][0], range[axis][1]);
            let mut probe = |t: f64| {
                let mut point = at;
                point[axis] = t;
                energy(point)
            };
            let (start_value, middle_value, end_value) =
                (probe(lo), probe(0.5 * (lo + hi)), probe(hi));
            let flat = |a: f64, b: f64| fabs(a - b) <= 1e-14 * fmax(1.0, fabs(a));
            if flat(start_value, middle_value) && flat(middle_value, end_value) {
                continue;
            }
            let one_dimensional = |t: f64| {
                let mut point = at;
                point[axis] = t;
                energy(point)
            };
            let (best, best_value) =
                golden(one_dimensional, range[axis][0], range[axis][1], tolerance)?;
            moved = fmax(moved, fabs(best - at[axis]));
            at[axis] = best;
            value = best_value;
        }
        if moved < tolerance {
            break;
        }
    }
    Some((at, value))
}

/// The same minimum, reached by following the force: BFGS over the two parameters with a backtracking line search.
///
/// [`minimise`] asks its caller for one number per point and gets there by coordinate descent, which converges
/// *linearly*. On the coupled quadratic the tests use, coordinate descent spends its entire 200-sweep budget —
/// **3 753 energy evaluations** — to land within `1e−9`, and this reaches the same point in **eleven** gradient
/// evaluations, two of which buy the curvature scale. That ratio is the reason a derivative is worth its algebra,
/// and it is not special to that surface: a stretch coordinate and a bend coordinate differ in curvature by a factor
/// of five, and a method that cannot learn the anisotropy pays for it at every step.
///
/// BFGS rather than a fixed step for the same reason: steepest descent on an anisotropic surface zigzags, because
/// its rate is the condition number rather than the error. A quasi-Newton update learns the anisotropy from the
/// steps it takes, which is what turns thousands of evaluations into eleven. It exists because [`gradient`] does:
/// before the analytic derivative there was nothing to follow, and [`minimise`]'s own doc said so.
///
/// The first step is pre-scaled by a one-sided difference of the gradient, because a quasi-Newton method that starts
/// from the identity assumes the parameters are in units where the curvature is one, and `(pm, degrees)` is not.
///
/// The contract is [`minimise`]'s, including the refusal: `None` if the minimum sits on a bracket edge, because that
/// is the caller's assumption failing rather than an answer. Two further `None`s are specific to following a
/// derivative and both are worth reporting rather than papering over — the line search finding no step that lowers
/// the value, and a gradient that points uphill, which is the shape a sign error in a force takes.
///
/// A coordinate the surface does not depend on is left where the caller put it, as in [`minimise`]: its gradient
/// component is zero, so the step along it is zero, and it is carried along rather than optimised.
///
/// # Panics
///
/// If `range` is reversed on either axis.
pub fn minimise_by_gradient<const N: usize>(
    value: impl FnMut([f64; N]) -> (f64, [f64; N]),
    start: [f64; N],
    range: [[f64; 2]; N],
    tolerance: f64,
) -> Option<([f64; N], f64)> {
    descend(value, start, range, tolerance, [false; N])
}

/// The same descent with coordinates `held`: their step component is zero at every iteration, so they stay exactly
/// where the caller put them and only the others are relaxed. Zeroing the *step* rather than trusting the gradient to
/// be zero is the point — the inverse Hessian can couple a held coordinate to a free one, and a relaxed scan that
/// drifts in the coordinate it is scanning is a scan of nothing.
fn descend<const N: usize>(
    mut value: impl FnMut([f64; N]) -> (f64, [f64; N]),
    start: [f64; N],
    range: [[f64; 2]; N],
    tolerance: f64,
    held: [bool; N],
) -> Option<([f64; N], f64)> {
    for (axis, bounds) in range.iter().enumerate() {
        let (low, high) = (bounds[0], bounds[1]);
        assert!(
            low < high,
            "bracket {axis} is not a bracket: {low} to {high}"
        );
    }
    let mut at = start;
    let mask = |g: &mut [f64; N]| {
        for (axis, held) in held.iter().enumerate() {
            if *held {
                g[axis] = 0.0;
            }
        }
    };
    let (mut here, mut gradient) = value(at);
    mask(&mut gradient);
    // The first inverse Hessian is a diagonal estimate from a difference of the gradient, and that is not a
    // convenience: the identity is a statement about units, and the caller's parameters have them. Water's surface
    // has a curvature of 4.5e−4 Ha/pm², so a first step of `−g` is four orders of magnitude too short and the
    // search stops where it started — which is exactly what happened before this existed, on the real molecule.
    // Two evaluations per coordinate buy the scale; a curvature that is not positive leaves that axis at one, which
    // is the uninformative answer rather than a wrong one.
    let mut inverse = [[0.0; N]; N];
    for (axis, row) in inverse.iter_mut().enumerate() {
        row[axis] = 1.0;
    }
    for (axis, bounds) in range.iter().enumerate() {
        if held[axis] {
            continue;
        }
        let (low, high) = (bounds[0], bounds[1]);
        let probe = fmax(1e-3 * (high - low), tolerance);
        let mut away = at;
        away[axis] += probe;
        if away[axis] <= high {
            let (_, moved) = value(away);
            let curvature = (moved[axis] - gradient[axis]) / probe;
            if curvature > 0.0 {
                inverse[axis][axis] = 1.0 / curvature;
            }
        }
    }
    for _ in 0..200 {
        // `p = −H g`. A quasi-Newton direction is a descent direction whenever `H` is positive definite, which the
        // curvature guard below keeps it.
        let mut step = [0.0; N];
        for row in 0..N {
            let mut total = 0.0;
            for (column, component) in gradient.iter().enumerate() {
                total += inverse[row][column] * component;
            }
            step[row] = -total;
        }
        for (axis, held) in held.iter().enumerate() {
            if *held {
                step[axis] = 0.0;
            }
        }
        let mut slope = 0.0;
        for axis in 0..N {
            slope += gradient[axis] * step[axis];
        }
        if slope >= 0.0 {
            // Either the point is stationary — a gradient of exactly zero, which is a legitimate answer and is
            // returned, since whether it is a minimum is not this function's to know — or the step points uphill,
            // which is a broken gradient and is refused.
            if gradient.iter().all(|component| *component == 0.0) {
                break;
            }
            return None;
        }
        // Backtracking: accept the first `t` that both stays inside the bracket and satisfies Armijo's condition.
        // `t = 1` is the quasi-Newton step itself and on the surfaces this is for it is accepted first time; the
        // halving is there for the first step, before the inverse Hessian has any information in it.
        #[cfg(test)]
        crate::gaussian_rhf::rebuild_trace::next_step();
        let mut t = 1.0;
        let mut accepted = None;
        for _ in 0..40 {
            let mut next = at;
            for axis in 0..N {
                next[axis] = at[axis] + t * step[axis];
            }
            let inside =
                (0..N).all(|axis| next[axis] >= range[axis][0] && next[axis] <= range[axis][1]);
            if inside {
                let (value_next, gradient_next) = value(next);
                if value_next <= here + 1e-4 * t * slope {
                    accepted = Some((next, value_next, gradient_next));
                    break;
                }
            }
            t *= 0.5;
        }
        let (next, value_next, mut gradient_next) = accepted?;
        mask(&mut gradient_next);
        let mut movement = [0.0; N];
        let mut change = [0.0; N];
        let mut curvature = 0.0;
        for axis in 0..N {
            movement[axis] = next[axis] - at[axis];
            change[axis] = gradient_next[axis] - gradient[axis];
            curvature += movement[axis] * change[axis];
        }
        // The BFGS update, skipped when the curvature is not positive: `sy ≤ 0` means the model has stopped being a
        // model of a minimum, and keeping the last matrix is a better guess than making it indefinite.
        if curvature > 1e-18 {
            let rho = 1.0 / curvature;
            let mut v = [[0.0; N]; N];
            for row in 0..N {
                for (column, delta) in change.iter().enumerate() {
                    v[row][column] =
                        if row == column { 1.0 } else { 0.0 } - rho * movement[row] * delta;
                }
            }
            let mut product = [[0.0; N]; N];
            for row in 0..N {
                for column in 0..N {
                    let mut total = 0.0;
                    for (inner, line) in inverse.iter().enumerate() {
                        total += v[row][inner] * line[column];
                    }
                    product[row][column] = total;
                }
            }
            for row in 0..N {
                for column in 0..N {
                    let mut total = rho * movement[row] * movement[column];
                    for inner in 0..N {
                        total += product[row][inner] * v[column][inner];
                    }
                    inverse[row][column] = total;
                }
            }
        }
        let mut travelled = 0.0f64;
        for component in movement {
            travelled = fmax(travelled, fabs(component));
        }
        at = next;
        here = value_next;
        gradient = gradient_next;
        if travelled < tolerance {
            break;
        }
    }
    for axis in 0..N {
        if fabs(at[axis] - range[axis][0]) < tolerance
            || fabs(at[axis] - range[axis][1]) < tolerance
        {
            return None;
        }
    }
    Some((at, here))
}

/// The curvature matrix `∂²E/∂q_i∂q_j` at a point, from central differences of the analytic gradient.
///
/// The second derivative of a surface that has a first derivative is cheaper and cleaner through the derivative than
/// through the value: four evaluations here against the five a second difference of energies needs, and the step can
/// be an order larger because the difference is taken of a quantity that is itself accurate to `1e−9` rather than of
/// energies that differ by the curvature term. The off-diagonal element is computed twice — once from each axis — and
/// the two are averaged, which is the only sense in which a finite-difference matrix is symmetric; the halved
/// difference between them is what the gates use to say the step is small enough.
///
/// This is the instrument a frequency needs: a mass-weighted curvature matrix is the harmonic problem, and the search
/// that learned its anisotropy from steps can now be told it.
///
/// # Panics
///
/// If `step` is not positive.
pub fn curvature<const N: usize>(
    mut value: impl FnMut([f64; N]) -> (f64, [f64; N]),
    at: [f64; N],
    step: f64,
) -> [[f64; N]; N] {
    assert!(step > 0.0, "a step of {step} is not a step");
    let mut matrix = [[0.0; N]; N];
    for axis in 0..N {
        let mut high = at;
        high[axis] += step;
        let mut low = at;
        low[axis] -= step;
        let (_, forward) = value(high);
        let (_, backward) = value(low);
        for other in 0..N {
            // Half of `∂g_other/∂q_axis`. Each element receives one half from its own axis and one from the axis it
            // is transposed with, so the matrix is symmetric by construction — which is what an eigenvalue needs,
            // and the diagonal receives its own term once because `axis == other` contributes it a single time.
            let half = (forward[other] - backward[other]) / (4.0 * step);
            matrix[axis][other] += half;
            matrix[other][axis] += half;
        }
    }
    matrix
}

/// The Cartesian curvature matrix `∂²E/∂R_iα∂R_jβ` for `N` nuclei, from central differences of the analytic gradient.
///
/// `slope` maps positions to `∂E/∂R` for every nucleus, which is [`gradient`]'s output as it comes back, unnegated:
/// the name of that function's argument says `force` and its value is the gradient — the field test's field, and the
/// sign of a spring here, are what settled it — so a caller who negates it gets a matrix whose eigenvalues all
/// change sign, which is a spectrum of imaginary frequencies for a molecule at its minimum. The matrix is written
/// `out[i][α][j][β]`. Every element is computed twice, once from each of the two displacements it belongs to, and the
/// halves are accumulated, which is again the only sense in which a finite-difference matrix is symmetric.
///
/// Three of the nine coordinates per atom describe where the *molecule* is, and the energy of an isolated molecule
/// does not depend on that: every rigid translation and rotation is a null direction of this matrix, whatever the
/// electrons are doing. That is an oracle no answer key has to provide, and it is why this exists beside
/// [`curvature`] rather than instead of it: the internal matrix says what the surface does, the Cartesian one also
/// says what it cannot do.
///
/// # Panics
///
/// If `step` is not positive.
pub fn curvature_cartesian<const N: usize>(
    mut slope: impl FnMut(&[[f64; 3]; N]) -> [[f64; 3]; N],
    at: &[[f64; 3]; N],
    step: f64,
    out: &mut [[[[f64; 3]; N]; 3]; N],
) {
    assert!(step > 0.0, "a step of {step} is not a step");
    *out = [[[[0.0; 3]; N]; 3]; N];
    for alpha in 0..N {
        for component in 0..3 {
            let mut forward = *at;
            let mut backward = *at;
            forward[alpha][component] += step;
            backward[alpha][component] -= step;
            let high = slope(&forward);
            let low = slope(&backward);
            for beta in 0..N {
                for other in 0..3 {
                    let half = (high[beta][other] - low[beta][other]) / (4.0 * step);
                    out[alpha][component][beta][other] += half;
                    out[beta][other][alpha][component] += half;
                }
            }
        }
    }
}

/// The normal modes: the eigenvalues of the mass-weighted Cartesian Hessian, ascending, `λ = ω²`.
///
/// [`curvature_cartesian`] returns a `3N × 3N` matrix in `Ha/bohr²`, and its entries are not comparable with each
/// other: a bohr of hydrogen and a bohr of oxygen are the same displacement and not the same motion. Weighting each
/// block by `1/√(m_i m_j)` is what makes the matrix's eigenvalues frequencies —
///
/// ```text
/// H̃_{ia,jb} = H_{ia,jb} / √(m_i m_j)     ⇒     det(H̃ − ω² 1) = 0,     λ = ω²,
/// ```
///
/// with `λ` in `Ha/(bohr² u)` when the masses are in atomic mass units and `ω` in hartree (`ħ = 1`). A wavenumber
/// is one line further on, `√(λ · u/m_e) × 219 474.631 363 604 cm⁻¹`, and it is the caller's line: this function
/// does not know what a wave number is, but it does not need to, because the harmonic problem *is* the eigenvalue
/// problem. For the diatomic it has a closed form — `ω² = k(1/m₁ + 1/m₂) = k/μ` — and that is what the unit tests
/// gate the weighting and the eigensolver against, with no molecule and no basis set in the way.
///
/// A **negative** eigenvalue is an imaginary frequency and is returned negative rather than dropped or taken in
/// absolute value. At a saddle the direction the molecule falls off is as much an answer as the ones it oscillates
/// in: the bend of a bent triatomic turns over to `−9.3e−5 Ha/deg²` at linearity, and a spectrum that printed the
/// magnitude of that would call a transition state a minimum with a strange number beside it.
///
/// ## Six of the nine are not vibrations, and only six
///
/// A non-linear molecule of `N` nuclei has `3N − 6` vibrations; the other six describe where it is and how it is
/// turned. At a **stationary point** all six are null vectors of the Cartesian Hessian exactly — a translated or
/// rotated copy has the same energy, so the second derivative along those directions is zero — and that is an oracle
/// that needs no answer key, which is why [`curvature_cartesian`] and its gates came first.
///
/// The word doing the work is *stationary*. A translation is null at every geometry, because it differences a sum
/// that is zero by construction and only the rounding of a zero survives. A rotation is null only where the gradient
/// is: each nucleus is swept along `∂E/∂R`, so the direction carries a curvature of `|∂E/∂R|/R` that the electrons
/// did not put there. STO-3G water's pinned reference geometry is a hundredth of a picometre from the minimum, and
/// its rotations still read `7.6e−4 Ha/bohr²` against a stiffest `8.0e−1` — a tenth of a per cent of the
/// stretch, which is nothing to a curvature and 2 600 times the rotation's own zero once the gradient is gone. That
/// ratio is the whole reason the water gate relaxes first and reads the spectrum after: a handful of gradient
/// evaluations, against a molecule whose frequencies depend on how far its geometry was left from the minimum.
///
/// ## What it does not return
///
/// The eigenvectors. A mode's *shape* is a statement about which nuclei move together, and the eigensolver inside
/// [`crate::rhf`] does produce them; they are not exposed here because nothing in this tree has needed one yet and an
/// unused return value is a signature written for a hypothesis. The spectrum alone is what a frequency is.
///
/// # Panics
///
/// If `3N` exceeds [`MAX_FUNCTIONS`] — the same dense cap the rest of this file lives under, `18`, so six nuclei —
/// if `out` has fewer than `3N` slots, or if a mass is not positive: the square root of a negative mass is not a
/// number, and every eigenvalue downstream would follow it there.
pub fn modes<const N: usize>(
    hessian: &[[[[f64; 3]; N]; 3]; N],
    masses: &[f64; N],
    out: &mut [f64],
) -> usize {
    let count = 3 * N;
    assert!(
        count <= MAX_FUNCTIONS,
        "3 × {N} coordinates is more than the {MAX_FUNCTIONS} the dense machinery holds"
    );
    assert!(out.len() >= count, "{} slots for {count} modes", out.len());
    let mut matrix: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for alpha in 0..N {
        assert!(
            masses[alpha] > 0.0,
            "atom {alpha} has mass {}",
            masses[alpha]
        );
        for component in 0..3 {
            for beta in 0..N {
                let weight = sqrt(masses[alpha] * masses[beta]);
                for other in 0..3 {
                    matrix[3 * alpha + component][3 * beta + other] =
                        hessian[alpha][component][beta][other] / weight;
                }
            }
        }
    }
    let mut vectors: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let values = jacobi(&mut matrix, count, &mut vectors);
    out[..count].copy_from_slice(&values[..count]);
    // Ascending, because the interesting end of a spectrum is the soft one: an imaginary mode is the *first* entry,
    // and a rotation left over from an unrelaxed geometry would hide at the bottom of the list otherwise. Insertion
    // sort: `3N ≤ 18`, and a real sort here would be an allocation or a dependency for nine numbers.
    for slot in 1..count {
        let mut at = slot;
        while at > 0 && out[at - 1] > out[at] {
            out.swap(at - 1, at);
            at -= 1;
        }
    }
    count
}

/// A relaxed scan: at each of the caller's values of `axis`, relax the *other* coordinate to its minimum.
///
/// Each point starts from the geometry the previous one relaxed to, and the first from `start`. That is what makes a
/// scan a curve rather than a series of unrelated minimisations — and what makes it cheap, since a neighbouring
/// geometry is already near the answer — and it is also what makes the caller responsible for the order of `values`:
/// a scan that walks out of order walks uphill.
///
/// Caller-owned, no allocation: `out` receives one relaxed geometry per value, in order. Returns how many points
/// relaxed. A point that refuses — the bracketing edge, a step that will not lower the value, a slope pointing
/// uphill — stops the scan there and leaves the rest of `out` as the caller had it, so a scan that could not finish
/// reads as short rather than as a curve with a clipped point in it. The values must sit strictly inside the bracket
/// on `axis`, which is the caller's assumption and is checked by the same edge rule.
///
/// # Panics
///
/// If `axis` is not `0` or `1`, if `out` is not the length of `values`, or if `range` is reversed on either axis.
pub fn scan<const N: usize>(
    mut value: impl FnMut([f64; N]) -> (f64, [f64; N]),
    start: [f64; N],
    range: [[f64; 2]; N],
    tolerance: f64,
    axis: usize,
    values: &[f64],
    out: &mut [[f64; N]],
) -> usize {
    assert!(axis < N, "axis {axis} is not one of {N}");
    assert_eq!(
        out.len(),
        values.len(),
        "{} slots for {} values",
        out.len(),
        values.len()
    );
    let mut held = [false; N];
    held[axis] = true;
    let mut at = start;
    let mut relaxed = 0;
    for (slot, &along) in out.iter_mut().zip(values) {
        at[axis] = along;
        let Some((geometry, _)) = descend(&mut value, at, range, tolerance, held) else {
            break;
        };
        *slot = geometry;
        at = geometry;
        relaxed += 1;
    }
    relaxed
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod performance_baseline {
    extern crate std;

    use super::{gradient, minimise_by_gradient, placement, Function, Primitive, MAX_FUNCTIONS};
    use crate::basis::{read, BasisSource};
    use crate::gaussian_rhf::rebuild_trace;
    use crate::nuclear::Licenced;

    struct OfflineBasis(std::string::String);

    impl Licenced for OfflineBasis {
        fn redistributable(&self) -> bool {
            false
        }
    }

    impl BasisSource for OfflineBasis {
        fn dataset(&self) -> &'static str {
            "bse-offline-gate"
        }
        fn revision(&self) -> &'static str {
            "2018-06-19"
        }
        fn text(&self) -> &str {
            &self.0
        }
    }

    #[test]
    #[ignore = "offline measurement: set HELICITY_BASIS_DIR to inspect screening headroom"]
    #[should_panic(expected = "Schwarz screening headroom")]
    fn water_dense_schwarz_headroom() {
        use helicity_dmath::{fabs, fmax, fmin, sqrt};

        let dir = std::env::var("HELICITY_BASIS_DIR").expect("set HELICITY_BASIS_DIR");
        let mut results = std::vec::Vec::new();
        // Same Cartesian geometry as the offline water energy gate (95.72 pm, 104.45°).
        let r = 95.72 / 52.917_721_054_4;
        let angle = 104.45 * core::f64::consts::PI / 360.0;
        let (sin, cos) = helicity_dmath::sin_cos(angle);
        let nuclei = [
            ([0.0; 3], 8.0),
            ([r * sin, -r * cos, 0.0], 1.0),
            ([-r * sin, -r * cos, 0.0], 1.0),
        ];
        for name in ["sto-3g", "6-31g"] {
            let path = std::format!("{dir}/{name}.json");
            let source = OfflineBasis(std::fs::read_to_string(path).expect("verified local basis"));
            let oxygen = read(&source, 8).expect("oxygen").basis;
            let hydrogen = read(&source, 1).expect("hydrogen").basis;
            let seed = Function::new(&[Primitive::s([0.0; 3], 1.0)], &[1.0]);
            let mut functions = [seed; MAX_FUNCTIONS];
            let mut used = 0;
            for (i, &(centre, _)) in nuclei.iter().enumerate() {
                let basis = if i == 0 { &oxygen } else { &hydrogen };
                used += placement(centre, basis, &mut functions[used..]).expect("place basis");
            }
            let (integrals, _) =
                super::assemble_with_screen(&functions[..used], &nuclei, false, None, None);
            let (screened, skipped) =
                super::assemble_with_screen(&functions[..used], &nuclei, true, None, None);
            assert!(skipped > 0, "{name}: skipped {skipped} ordered quartets");
            // pair_index uses the maximum basis width, leaving holes for small bases.
            let pairs: std::vec::Vec<_> = (0..used)
                .flat_map(|i| (0..=i).map(move |j| crate::rhf::pair_index(i, j)))
                .collect();
            let mut peak = 0.0;
            let mut min_bound = f64::INFINITY;
            let mut max_violation = 0.0;
            let mut exact_zeros = 0;
            for (i, &p) in pairs.iter().enumerate() {
                for &q in &pairs[..=i] {
                    let dense = integrals.eri[p][q];
                    let sparse = screened.eri[p][q];
                    assert_eq!(
                        dense.to_bits(),
                        sparse.to_bits(),
                        "{name}: ({p},{q}) residue {:e}",
                        sparse - dense
                    );
                    let entry = fabs(dense);
                    let bound = sqrt(fabs(integrals.eri[p][p])) * sqrt(fabs(integrals.eri[q][q]));
                    peak = fmax(peak, entry);
                    min_bound = fmin(min_bound, bound);
                    max_violation = fmax(max_violation, entry - bound);
                    exact_zeros += usize::from(entry == 0.0);
                }
            }
            assert!(
                max_violation <= 1e-13 * peak,
                "{name}: bound violation {max_violation:e}"
            );
            results.push((name, peak, min_bound, max_violation, exact_zeros, skipped));
        }
        panic!("Schwarz screening headroom (basis, peak, min bound, violation, zeros, skips): {results:?}");
    }

    #[test]
    #[ignore = "offline measurement: set HELICITY_BASIS_DIR to verify cache reuse across displacements"]
    #[should_panic(expected = "water one-electron cache hits")]
    fn water_displacement_cache_preserves_integral_and_gradient_bits() {
        let dir = std::env::var("HELICITY_BASIS_DIR").expect("set HELICITY_BASIS_DIR");
        let mut results = std::vec::Vec::new();
        for name in ["sto-3g", "6-31g"] {
            let source = OfflineBasis(
                std::fs::read_to_string(std::format!("{dir}/{name}.json"))
                    .expect("verified local basis"),
            );
            let oxygen = read(&source, 8).expect("oxygen").basis;
            let hydrogen = read(&source, 1).expect("hydrogen").basis;
            let mut cache = super::GradientCache::default();
            for (step, displacement) in [0.0, 0.001, 0.001].into_iter().enumerate() {
                let nuclei = [
                    ([0.0; 3], 8.0),
                    ([1.43 + displacement, -1.11, 0.0], 1.0),
                    ([-1.43, -1.11, 0.0], 1.0),
                ];
                let seed = Function::new(&[Primitive::s([0.0; 3], 1.0)], &[1.0]);
                let mut functions = [seed; MAX_FUNCTIONS];
                let mut used = 0;
                for (i, &(centre, _)) in nuclei.iter().enumerate() {
                    let basis = if i == 0 { &oxygen } else { &hydrogen };
                    used += placement(centre, basis, &mut functions[used..]).expect("place basis");
                }
                let functions = &functions[..used];
                let fresh = super::assemble(functions, &nuclei);
                let mut cached_force = [[0.0; 3]; 3];
                let mut fresh_force = [[0.0; 3]; 3];
                let cached = cache.gradient(functions, &nuclei, 10, 200, &mut cached_force);
                let reference = gradient(functions, &nuclei, 10, 200, &mut fresh_force);
                assert_eq!(
                    cached.energy.to_bits(),
                    reference.energy.to_bits(),
                    "{name}: energy"
                );
                assert_eq!(
                    cached_force.map(|r| r.map(f64::to_bits)),
                    fresh_force.map(|r| r.map(f64::to_bits)),
                    "{name}: gradient"
                );
                for (cached, dense) in [
                    (&cache.s, &fresh.s),
                    (&cache.t, &fresh.t),
                    (&cache.v, &fresh.v),
                ] {
                    for (row, reference) in cached.iter().zip(dense) {
                        assert_eq!(
                            row.map(f64::to_bits),
                            reference.map(f64::to_bits),
                            "{name}: matrix"
                        );
                    }
                }
                let pairs = used * (used + 1) / 2;
                let stayed = used - hydrogen.functions();
                let expected = match step {
                    0 => [0, 0],
                    1 => [stayed * (stayed + 1) / 2, 0],
                    _ => [pairs, pairs],
                };
                assert_eq!(
                    cache.hits, expected,
                    "{name}: S/T and V reuse at displacement {displacement}"
                );
                results.push((name, displacement, cache.hits));
            }
        }
        panic!("water one-electron cache hits (basis, displacement, [S/T,V]): {results:?}");
    }

    #[test]
    #[ignore = "offline measurement: set HELICITY_BASIS_DIR; the final assertion prints the baseline"]
    #[should_panic(expected = "integral rebuild baseline (S,T,V,ERI,SCF)")]
    fn water_gradient_and_bfgs_rebuild_counts() {
        let dir = std::env::var("HELICITY_BASIS_DIR").expect("set HELICITY_BASIS_DIR");
        let mut results = std::vec::Vec::new();
        for name in ["sto-3g", "6-31g"] {
            let path = std::format!("{dir}/{name}.json");
            let source = OfflineBasis(std::fs::read_to_string(path).expect("verified local basis"));
            let oxygen = read(&source, 8).expect("oxygen").basis;
            let hydrogen = read(&source, 1).expect("hydrogen").basis;
            // Fixed angle, vary the symmetric stretch. Both hydrogens move; their
            // Cartesian gradients project onto the same internal coordinate.
            let value = |[r]: [f64; 1]| {
                let directions = [
                    [0.0; 3],
                    [0.77, -0.638_043_885_637_049, 0.0],
                    [-0.77, -0.638_043_885_637_049, 0.0],
                ];
                let mut nuclei = [([0.0; 3], 8.0), ([0.0; 3], 1.0), ([0.0; 3], 1.0)];
                let seed = Function::new(&[Primitive::s([0.0; 3], 1.0)], &[1.0]);
                let mut functions = [seed; MAX_FUNCTIONS];
                let mut used = 0;
                for (i, direction) in directions.iter().enumerate() {
                    nuclei[i].0 = direction.map(|x| x * r);
                    let basis = if i == 0 { &oxygen } else { &hydrogen };
                    used +=
                        placement(nuclei[i].0, basis, &mut functions[used..]).expect("place basis");
                }
                let mut derivatives = [[0.0; 3]; 3];
                let solution = gradient(&functions[..used], &nuclei, 10, 200, &mut derivatives);
                let projected = (1..3)
                    .map(|i| {
                        (0..3)
                            .map(|j| derivatives[i][j] * directions[i][j])
                            .sum::<f64>()
                    })
                    .sum();
                (solution.energy, [projected])
            };
            rebuild_trace::start();
            value([2.0]);
            let gradient = rebuild_trace::finish();
            assert_eq!(&gradient[..], &[[1; 5]], "{name}: single analytic gradient");

            rebuild_trace::start();
            let minimum = minimise_by_gradient(value, [2.0], [[1.5, 2.3]], 1e-6);
            let optimisation = rebuild_trace::finish();
            assert!(
                minimum.is_some(),
                "{name}: stretch did not relax: {optimisation:?}"
            );
            assert_eq!(
                optimisation[0], [2; 5],
                "{name}: initial value and scale probe"
            );
            assert!(optimisation.len() > 1, "{name}: no BFGS steps");
            results.push((name, gradient, optimisation));
        }
        panic!("integral rebuild baseline (S,T,V,ERI,SCF): {results:?}; first BFGS bin is setup");
    }
}

#[cfg(test)]
mod integral_audit {
    extern crate std;

    use super::{
        assemble_with_screen, gradient_from_integrals, placement, Function, GradientCache,
        Integrals, Primitive, MAX_FUNCTIONS,
    };
    use crate::basis::{read, Basis, BasisSource};
    use crate::nuclear::Licenced;

    pub(super) struct OfflineBasis(std::string::String);

    impl Licenced for OfflineBasis {
        fn redistributable(&self) -> bool {
            false
        }
    }

    impl BasisSource for OfflineBasis {
        fn dataset(&self) -> &'static str {
            "bse-offline-gate"
        }
        fn revision(&self) -> &'static str {
            "2018-06-19"
        }
        fn text(&self) -> &str {
            &self.0
        }
    }

    pub(super) fn load(name: &str) -> (Basis, Basis) {
        let dir = std::env::var("HELICITY_BASIS_DIR").expect("set HELICITY_BASIS_DIR");
        let path = std::format!("{dir}/{name}.json");
        let source = OfflineBasis(std::fs::read_to_string(path).expect("verified local basis"));
        (
            read(&source, 8).expect("oxygen").basis,
            read(&source, 1).expect("hydrogen").basis,
        )
    }

    pub(super) fn place(
        nuclei: &[([f64; 3], f64)],
        oxygen: &Basis,
        hydrogen: &Basis,
    ) -> std::vec::Vec<Function> {
        let seed = Function::new(&[Primitive::s([0.0; 3], 1.0)], &[1.0]);
        let mut functions = std::vec::Vec::new();
        for &(centre, charge) in nuclei {
            let mut room = [seed; MAX_FUNCTIONS];
            let basis = if charge == 8.0 { oxygen } else { hydrogen };
            let n = placement(centre, basis, &mut room).expect("place basis");
            functions.extend_from_slice(&room[..n]);
        }
        functions
    }

    pub(super) fn water(displacement: f64) -> [([f64; 3], f64); 3] {
        let r = 95.72 / 52.917_721_054_4;
        let (sin, cos) = helicity_dmath::sin_cos(104.45 * core::f64::consts::PI / 360.0);
        [
            ([0.0; 3], 8.0),
            ([r * sin + displacement, -r * cos, 0.0], 1.0),
            ([-r * sin, -r * cos, 0.0], 1.0),
        ]
    }

    fn compare<const N: usize>(case: &str, quantity: &str, values: [&[[f64; N]]; 3]) {
        let [dense, screened, cached] = values;
        // Hashes summarize the large matrices in the printed table. Every entry
        // is compared directly below; a hash collision cannot hide a mismatch.
        let hash = |rows: &[[f64; N]]| {
            rows.iter()
                .flatten()
                .fold(0xcbf2_9ce4_8422_2325_u64, |h, x| {
                    (h ^ x.to_bits()).wrapping_mul(0x100_0000_01b3)
                })
        };
        assert_eq!(dense.len(), screened.len());
        assert_eq!(dense.len(), cached.len());
        for ((i, a), (b, c)) in dense.iter().enumerate().zip(screened.iter().zip(cached)) {
            for (j, ((x, y), z)) in a.iter().zip(b).zip(c).enumerate() {
                let (d, s, c) = (x.to_bits(), y.to_bits(), z.to_bits());
                assert!(
                    x.is_finite() && d == s && d == c,
                    "{case} {quantity}[{i}][{j}]: dense={d:016x} screened={s:016x} cached={c:016x}"
                );
            }
        }
        std::println!(
            "| {case} {quantity} ({} entries, hash) | {:016x} | {:016x} | {:016x} | equal |",
            dense.len() * N,
            hash(dense),
            hash(screened),
            hash(cached)
        );
    }

    fn matrices(case: &str, [a, b, c]: [&Integrals; 3]) {
        compare(case, "S", [&a.s, &b.s, &c.s]);
        compare(case, "T", [&a.t, &b.t, &c.t]);
        compare(case, "V", [&a.v, &b.v, &c.v]);
        compare(case, "ERI", [&a.eri, &b.eri, &c.eri].map(|r| &**r as &[_]));
    }

    #[test]
    #[ignore = "requires local BSE basis files; set HELICITY_BASIS_DIR"]
    fn three_way_integral_gradient_bits() {
        std::println!("cargo test -q -p helicity-laws --lib three_way_integral_gradient_bits -- --ignored --nocapture");
        std::println!("| number | dense | screened | cached | verdict |");
        std::println!("| --- | --- | --- | --- | --- |");
        for name in ["sto-3g", "6-31g"] {
            let (oxygen, hydrogen) = load(name);
            let mut water_cache = GradientCache::default();
            let mut hydrogen_cache = GradientCache::default();
            let h2 = [([0.0; 3], 1.0), ([0.0, 0.0, 1.4], 1.0)];
            for (label, nuclei, nelec, cache) in [
                ("water", &water(0.0)[..], 10, &mut water_cache),
                ("H2", &h2[..], 2, &mut hydrogen_cache),
            ] {
                for displacement in [0.0, 0.001, 0.001] {
                    let mut nuclei = nuclei.to_vec();
                    nuclei[1].0[0] += displacement;
                    let functions = place(&nuclei, &oxygen, &hydrogen);
                    let case = std::format!("{name} {label} dx={displacement} bohr");
                    let (dense, dense_skips) =
                        assemble_with_screen(&functions, &nuclei, false, None, None);
                    let (screened, skipped) =
                        assemble_with_screen(&functions, &nuclei, true, None, None);
                    let (cached, cache_skips) =
                        assemble_with_screen(&functions, &nuclei, true, Some(cache), None);
                    assert_eq!(dense_skips, 0);
                    assert_eq!(skipped, cache_skips);
                    if nelec == 10 {
                        assert!(skipped > 0);
                    }
                    if displacement > 0.0 {
                        assert!(cache.hits[0] > 0);
                    }
                    let variants = [&dense, &screened, &cached];
                    matrices(&case, variants);
                    let mut forces = [[[0.0; 3]; 3]; 3];
                    let mut energy = [0; 3];
                    for (i, integrals) in variants.into_iter().enumerate() {
                        let solution = gradient_from_integrals(
                            &functions,
                            &nuclei,
                            nelec,
                            200,
                            &mut forces[i],
                            integrals,
                        );
                        assert!(
                            solution.stationarity < 1e-9,
                            "{case}: SCF residual {}",
                            solution.stationarity
                        );
                        energy[i] = solution.energy.to_bits();
                    }
                    assert_eq!(energy, [energy[0]; 3], "{case}: total energy bits");
                    std::println!(
                        "| {case} E (Ha bits) | {:016x} | {:016x} | {:016x} | equal |",
                        energy[0],
                        energy[1],
                        energy[2]
                    );
                    for i in 0..nuclei.len() {
                        for j in 0..3 {
                            let [a, b, c] = forces.map(|g| g[i][j].to_bits());
                            assert!(
                                a == b && a == c,
                                "{case}: gradient[{i}][{j}] {a:016x} {b:016x} {c:016x}"
                            );
                            std::println!(
                                "| {case} dE[{i}][{j}] (Ha/bohr bits) | {a:016x} | {b:016x} | {c:016x} | equal |"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod integral_speed {
    extern crate std;

    use super::integral_audit::{load, place, water};
    use super::{assemble_with_screen, gradient_from_integrals, GradientCache};
    use crate::gaussian_rhf::rebuild_trace;

    #[test]
    #[ignore = "serial controlled benchmark: set HELICITY_BASIS_DIR and use --test-threads=1"]
    fn interleaved_water_gradients() {
        use std::io::{stdin, stdout, Write};
        std::println!(
            "cargo test -q -p helicity-laws --lib interleaved_water_gradients -- \
                       --ignored --nocapture --test-threads=1"
        );
        let external_timer = std::env::var_os("HELICITY_EXTERNAL_TIMER").is_some();
        let signal = |event: &str, name: &str, round: usize, mode: &str| {
            if external_timer {
                std::println!("timer | {event} | {name} | {round} | {mode}");
                stdout().flush().expect("flush timing marker");
                let mut ack = std::string::String::new();
                stdin().read_line(&mut ack).expect("timer acknowledgement");
                assert_eq!(ack.trim(), "ok");
            }
        };
        // Each mode occupies each ordinal position twice. Warm the cache from
        // the undisplaced geometry outside the interval; report steady-state
        // displacement cost, not a cold or end-to-end optimisation speedup.
        let orders = [
            [0, 1, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
            [1, 0, 2],
            [0, 2, 1],
        ];
        let modes = ["dense", "screened", "cached"];
        for name in ["sto-3g", "6-31g"] {
            let (oxygen, hydrogen) = load(name);
            let initial = water(0.0);
            let displaced = water(0.001);
            let initial_functions = place(&initial, &oxygen, &hydrogen);
            let functions = place(&displaced, &oxygen, &hydrogen);
            let pairs = functions.len() * (functions.len() + 1) / 2;
            let mut work = [None; 3];
            let mut expected_bits = None;
            for (round, order) in orders.into_iter().enumerate() {
                for mode in order {
                    let mut cache = GradientCache::default();
                    if mode == 2 {
                        assemble_with_screen(
                            &initial_functions,
                            &initial,
                            true,
                            Some(&mut cache),
                            None,
                        );
                    }
                    let mut force = [[0.0; 3]; 3];
                    rebuild_trace::start();
                    signal("start", name, round, modes[mode]);
                    let (integrals, skips) = assemble_with_screen(
                        &functions,
                        &displaced,
                        mode != 0,
                        if mode == 2 { Some(&mut cache) } else { None },
                        None,
                    );
                    let solution = gradient_from_integrals(
                        &functions, &displaced, 10, 200, &mut force, &integrals,
                    );
                    signal("stop", name, round, modes[mode]);
                    let trace = rebuild_trace::finish();
                    assert_eq!(
                        trace.as_slice(),
                        &[[1; 5]],
                        "one assembly / SCF per gradient"
                    );
                    assert!(solution.stationarity < 1e-9);
                    let bits = (
                        solution.energy.to_bits(),
                        force.map(|row| row.map(f64::to_bits)),
                    );
                    assert_eq!(
                        *expected_bits.get_or_insert(bits),
                        bits,
                        "{name}: timed workload changed numerically"
                    );
                    let hits = cache.hits;
                    let expected_work = (skips, hits);
                    assert_eq!(*work[mode].get_or_insert(expected_work), expected_work);
                    std::println!(
                        "raw | {name} | {round} | {} | {skips} skipped | {hits:?} hits |",
                        modes[mode]
                    );
                }
            }
            assert_eq!(work[0], Some((0, [0, 0])));
            let (screened, hits) = work[1].expect("screened measurements");
            assert!(screened > 0 && hits == [0, 0]);
            let (cached, hits) = work[2].expect("cached measurements");
            let fixed = functions.len() - hydrogen.functions();
            assert_eq!((cached, hits), (screened, [fixed * (fixed + 1) / 2, 0]));
            for mode in 0..3 {
                let (skips, [st, v]) = work[mode].expect("sampled mode");
                std::println!("summary | {name} | {} | \
                               {}/{} quartets evaluated | S/T {st}/{pairs} reused | V {v}/{pairs} reused |",
                               modes[mode], pairs*pairs-skips, pairs*pairs);
            }
        }
    }
}
