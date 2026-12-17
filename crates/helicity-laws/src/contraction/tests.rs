//! The gates a contracted basis is held to, none of which needs a published number.
//!
//! The document below is schema `0.1` in shape and this file's invention in every number — the same rule
//! `basis/tests.rs` follows, for the same reason: what is being gated is the arithmetic of contraction, not a basis
//! set. Its six elements are six cases, keyed by `Z` so that one literal supplies all of them:
//!
//! | `Z` | what it is | functions |
//! |---|---|---|
//! | 1 | three unit-coefficient shells: an *uncontracted* basis with three primitives | 3 |
//! | 2 | two functions over three primitives each, from the same exponents | 2 |
//! | 3 | one function over three primitives | 1 |
//! | 4 | three `s` and three `p` single-primitive shells: the uncontracted basis with `p` | 6 |
//! | 5 | one `sp` shell: two angular momenta sharing one exponent set | 4 |
//! | 6 | the `s` column of element 5, alone | 1 |
//! | 7 | one `d` column over two primitives: six Cartesian components | 6 |
//!
//! Elements 1 and 4 are the bit-for-bit gate: an uncontracted basis through this file must be the calculation
//! [`crate::gaussian_rhf::solve`] does, and "must be" means `to_bits`. Elements 1, 2 and 3 are the variational
//! ladder: contracting three primitives into two functions and then into one can only *raise* the energy, because
//! each basis spans a subspace of the one before it. Elements 5 and 6 gate the `sp` shell against the `s` shell it
//! shares its coefficients with, and the three `p` components against each other.

use core::cell::Cell;
use core::fmt::Write as _;

use helicity_dmath::{fabs, fmax, is_finite, sin_cos, sqrt};

use super::*;
use crate::basis::{basis_cartesian, Basis};
use crate::gaussian::Primitive;
use crate::gaussian_rhf;
use crate::rhf::MAX_FUNCTIONS;

/// Six cases in one document; see the table in the module doc.
const OWN: &str = concat!(
    r#"{"molssi_bse_schema":{"schema_version":"0.1"},"elements":{"#,
    r#""1":{"electron_shells":["#,
    r#"{"function_type":"gto","angular_momentum":[0],"exponents":["0.3000000E+01"],"#,
    r#""coefficients":[["0.1000000E+01"]]},"#,
    r#"{"function_type":"gto","angular_momentum":[0],"exponents":["0.1500000E+01"],"#,
    r#""coefficients":[["0.1000000E+01"]]},"#,
    r#"{"function_type":"gto","angular_momentum":[0],"exponents":["0.7500000E+00"],"#,
    r#""coefficients":[["0.1000000E+01"]]}]},"#,
    r#""2":{"electron_shells":["#,
    r#"{"function_type":"gto","angular_momentum":[0],"#,
    r#""exponents":["0.3000000E+01","0.1500000E+01","0.7500000E+00"],"#,
    r#""coefficients":[["0.9000000E+00","-0.2000000E+00","0.0000000E+00"]]},"#,
    r#"{"function_type":"gto","angular_momentum":[0],"#,
    r#""exponents":["0.3000000E+01","0.1500000E+01","0.7500000E+00"],"#,
    r#""coefficients":[["0.0000000E+00","0.5000000E+00","0.7000000E+00"]]}]},"#,
    r#""3":{"electron_shells":["#,
    r#"{"function_type":"gto","angular_momentum":[0],"#,
    r#""exponents":["0.3000000E+01","0.1500000E+01","0.7500000E+00"],"#,
    r#""coefficients":[["0.4000000E+00","0.8000000E+00","0.6000000E+00"]]}]},"#,
    r#""4":{"electron_shells":["#,
    r#"{"function_type":"gto","angular_momentum":[0],"exponents":["0.3000000E+01"],"#,
    r#""coefficients":[["0.1000000E+01"]]},"#,
    r#"{"function_type":"gto","angular_momentum":[0],"exponents":["0.1500000E+01"],"#,
    r#""coefficients":[["0.1000000E+01"]]},"#,
    r#"{"function_type":"gto","angular_momentum":[0],"exponents":["0.7500000E+00"],"#,
    r#""coefficients":[["0.1000000E+01"]]},"#,
    r#"{"function_type":"gto","angular_momentum":[1],"exponents":["0.3000000E+01"],"#,
    r#""coefficients":[["0.1000000E+01"]]},"#,
    r#"{"function_type":"gto","angular_momentum":[1],"exponents":["0.1500000E+01"],"#,
    r#""coefficients":[["0.1000000E+01"]]},"#,
    r#"{"function_type":"gto","angular_momentum":[1],"exponents":["0.7500000E+00"],"#,
    r#""coefficients":[["0.1000000E+01"]]}]},"#,
    r#""5":{"electron_shells":["#,
    r#"{"function_type":"gto","angular_momentum":[0,1],"#,
    r#""exponents":["0.2000000E+01","0.1000000E+01"],"#,
    r#""coefficients":[["0.3000000E+00","0.7000000E+00"],["0.2500000E+00","0.6500000E+00"]]}]},"#,
    r#""6":{"electron_shells":["#,
    r#"{"function_type":"gto","angular_momentum":[0],"#,
    r#""exponents":["0.2000000E+01","0.1000000E+01"],"#,
    r#""coefficients":[["0.3000000E+00","0.7000000E+00"]]}]},"#,
    // A `d` column: two primitives, one contraction, six Cartesian functions.
    r#""7":{"electron_shells":["#,
    r#"{"function_type":"gto","angular_momentum":[2],"#,
    r#""exponents":["0.1200000E+01","0.4000000E+00"],"#,
    r#""coefficients":[["0.4500000E+00","0.6200000E+00"]]}]}}}"#,
);

/// The origin, where every case's functions sit.
const O: [f64; 3] = [0.0, 0.0, 0.0];

fn element(z: u8) -> Basis {
    // The Cartesian claim is made for every case here, including the `s`-and-`p` ones it says nothing about: a
    // document with no `d` column reads identically through either entry point, and that identity is itself a gate
    // in `basis/tests.rs`.
    basis_cartesian(OWN, z).expect("the test document parses")
}

fn place(z: u8, out: &mut [Function]) -> usize {
    placement(O, &element(z), out).expect("the destination is big enough")
}

/// The same function, moved by `d`: every primitive's centre shifts, and the coefficients and the normalisation
/// are untouched, because a Gaussian is translation invariant and its self-overlap is too.
fn shift(function: &Function, d: [f64; 3]) -> Function {
    let mut primitives = [Primitive::s(O, 1.0); MAX_CONTRACTED];
    let mut coefficients = [0.0; MAX_CONTRACTED];
    for k in 0..function.count() {
        let p = function.primitive(k);
        primitives[k] = Primitive {
            centre: [p.centre[0] + d[0], p.centre[1] + d[1], p.centre[2] + d[2]],
            ..*p
        };
        coefficients[k] = function.coefficient(k);
    }
    // Through the constructor, so the unit-self-overlap invariant survives the move: a Gaussian's self-overlap
    // does not depend on where it sits, and the renormalisation is a division by 1 to within the last bit.
    Function::new(
        &primitives[..function.count()],
        &coefficients[..function.count()],
    )
}

/// A scratch destination, big enough for any case here.
fn room() -> [Function; MAX_FUNCTIONS] {
    [Function::new(&[Primitive::s(O, 1.0)], &[1.0]); MAX_FUNCTIONS]
}

/// The same basis as plain primitives, one primitive per function — what the uncontracted path expects.
///
/// Built from the *parsed* exponents rather than from the literals, so that both paths are handed the same bits:
/// `"0.3000000E+01"` is 3.0 to within one rounding, and which side of that rounding it lands on is irrelevant here.
fn uncontracted(centre: [f64; 3], element: &Basis) -> ([Primitive; MAX_FUNCTIONS], usize) {
    let mut out = [Primitive::s(centre, 1.0); MAX_FUNCTIONS];
    let mut n = 0;
    for shell in element.shells() {
        for column in 0..shell.columns() {
            assert!(shell.is_uncontracted(column), "not an uncontracted basis");
            let components = shell.cartesians(column);
            for axis in 0..components {
                let alpha = shell.exponent(0);
                out[n] = if components == 1 {
                    Primitive::s(centre, alpha)
                } else {
                    Primitive::p(centre, alpha, axis as u8)
                };
                n += 1;
            }
        }
    }
    (out, n)
}

/// A fixed buffer to write an error message into: `no_std`, but a message is still worth gating.
struct Sink {
    bytes: [u8; 64],
    len: usize,
}

impl Sink {
    fn text(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).expect("ASCII")
    }
}

impl core::fmt::Write for Sink {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let end = self.len + s.len();
        if end > self.bytes.len() {
            return Err(core::fmt::Error);
        }
        self.bytes[self.len..end].copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

#[test]
fn an_uncontracted_basis_is_the_same_calculation_to_the_last_bit() {
    // Two electrons on one centre, and ten: the `s`-only case and the case with `p`. The gate is that the sums in
    // `assemble` are *transparent* when they have one term — a factor of 1.0, a normalisation of √1 — because a
    // contraction layer that perturbs the basis it was handed is a contraction layer nobody can compare with
    // anything.
    for (z, electrons, iterations) in [(1u8, 2usize, 60usize), (4, 10, 60)] {
        let mut functions = room();
        let count = place(z, &mut functions);
        let (primitives, primitives_count) = uncontracted(O, &element(z));
        assert_eq!(count, primitives_count, "Z={z}");

        let nuclei = [(O, 0.5 * electrons as f64)];
        let contracted = solve(&functions[..count], &nuclei, electrons, iterations);
        let plain = gaussian_rhf::solve(
            &primitives[..primitives_count],
            &nuclei,
            electrons,
            iterations,
        );
        assert!(
            is_finite(contracted.energy) && is_finite(plain.energy),
            "Z={z}"
        );
        assert_eq!(
            contracted.energy.to_bits(),
            plain.energy.to_bits(),
            "Z={z}: {} against {}",
            contracted.energy,
            plain.energy
        );
        assert_eq!(contracted.iterations, plain.iterations, "Z={z}");
    }
}

#[test]
fn contracting_cannot_lower_the_energy() {
    // Three primitives in three functions, then two, then one. Each basis spans a subspace of the one before it, so
    // the variational principle makes the energies climb — and the climb has to be strict, because a layer that
    // expanded a contraction back into its primitives would show no climb at all.
    let nuclei = [(O, 2.0)];
    let energies: [f64; 3] = [1u8, 2, 3].map(|z| {
        let mut functions = room();
        let count = place(z, &mut functions);
        solve(&functions[..count], &nuclei, 2, 60).energy
    });
    assert!(
        energies[0] < energies[1],
        "two functions beat three: {} against {}",
        energies[1],
        energies[0]
    );
    assert!(
        energies[1] < energies[2],
        "one function beat two: {} against {}",
        energies[2],
        energies[1]
    );
    // No published number is quoted here on purpose: the ladder is a statement about the *spaces*, and the bound
    // that would make it quantitative (the exact two-electron ground state) is not something this file has. What is
    // checked is that all three are converged, bound numbers and not the detritus of a loop that diverged.
    for energy in energies {
        assert!(
            is_finite(energy) && energy < 0.0,
            "the loop did not converge: {energy}"
        );
    }
}

#[test]
fn the_s_column_of_an_sp_shell_is_the_s_column_alone() {
    // Element 5 is one shell with two angular momenta; element 6 is the same `s` column written as its own shell.
    // The `s` function must be *the same function* — same coefficients, same overlap — which is what says the two
    // columns of an `sp` shell were read as columns over one exponent set rather than as two shells in a row.
    let mut sp = room();
    let sp_count = place(5, &mut sp);
    let mut alone = room();
    let alone_count = place(6, &mut alone);
    assert_eq!((sp_count, alone_count), (4, 1));

    assert_eq!(sp[0].count(), alone[0].count());
    for k in 0..sp[0].count() {
        assert_eq!(
            sp[0].coefficient(k).to_bits(),
            alone[0].coefficient(k).to_bits(),
            "coefficient {k}"
        );
    }
    let one = assemble(&[sp[0]], &[(O, 8.0)]);
    let other = assemble(&[alone[0]], &[(O, 8.0)]);
    assert_eq!(one.s[0][0].to_bits(), other.s[0][0].to_bits());
    assert_eq!(one.t[0][0].to_bits(), other.t[0][0].to_bits());
    assert_eq!(one.v[0][0].to_bits(), other.v[0][0].to_bits());
}

#[test]
fn a_p_column_is_three_components_of_equal_weight() {
    // The three functions after element 5's `s` are `pₓ`, `p_y` and `p_z`. They share one exponent set and one
    // coefficient column, so nothing but the axis label distinguishes them: their overlaps with themselves, their
    // kinetic energies and their attractions must agree to the last few bits, and they must not overlap each other.
    let mut functions = room();
    let count = place(5, &mut functions);
    let integrals = assemble(&functions[..count], &[(O, 8.0)]);
    for component in 1..4 {
        assert!(
            fabs(integrals.s[component][component] - 1.0) < 1e-14,
            "p component {component} self-overlap {}",
            integrals.s[component][component]
        );
        assert!(
            fabs(integrals.t[component][component] - integrals.t[1][1]) < 1e-14,
            "p component {component} kinetic {}",
            integrals.t[component][component]
        );
        assert!(
            fabs(integrals.v[component][component] - integrals.v[1][1]) < 1e-14,
            "p component {component} attraction {}",
            integrals.v[component][component]
        );
        for other in 1..component {
            assert!(fabs(integrals.s[component][other]) < 1e-15, "pₓ·p_y");
        }
        // An `s` and a `p` on one centre are orthogonal, and the integral is the only place it can be checked.
        assert!(fabs(integrals.s[0][component]) < 1e-15, "s·p");
    }
}

#[test]
fn every_function_carries_unit_self_overlap() {
    // The normalisation is what makes a density matrix mean the same thing as it does in the uncontracted code:
    // the diagonal of `S` is 1 whatever the contraction was. A layer that divided by the wrong power of `Q` would
    // pass every energy test by absorbing the error into the coefficients and fail here.
    for z in 1u8..8 {
        let mut functions = room();
        let count = place(z, &mut functions);
        for function in &functions[..count] {
            assert!(
                fabs(function.self_overlap() - 1.0) < 1e-14,
                "Z={z}: self-overlap {}",
                function.self_overlap()
            );
        }
        let integrals = assemble(&functions[..count], &[(O, 8.0)]);
        for i in 0..count {
            assert!(
                fabs(integrals.s[i][i] - 1.0) < 1e-14,
                "Z={z}: S[{i}][{i}] = {}",
                integrals.s[i][i]
            );
        }
    }
}

#[test]
fn scaling_a_column_does_not_change_the_function() {
    // The coefficients are a direction, not a magnitude: doubling every one of them must give the same function,
    // bit for bit, because the normalisation divides by the square root of the self-overlap and both scale by two.
    let primitives = [
        Primitive::s(O, 3.0),
        Primitive::s(O, 1.5),
        Primitive::s(O, 0.75),
    ];
    let coefficients = [0.9, -0.2, 0.4];
    let scaled = [1.8, -0.4, 0.8];
    let one = Function::new(&primitives, &coefficients);
    let two = Function::new(&primitives, &scaled);
    for k in 0..3 {
        assert_eq!(one.coefficient(k).to_bits(), two.coefficient(k).to_bits());
    }
}

#[test]
fn a_d_column_is_six_components_and_symmetry_orders_them() {
    // One `d` column over two primitives becomes six functions. Three of them are the axial quadratics and three
    // are the mixed ones, and the *only* thing separating them is which monomial each carries — so the axial three
    // must agree with each other to the last bits, the mixed three must agree with each other, and an axial element
    // must differ from a mixed one. A layer that emitted `(2l+1)`-style components, or that got the order wrong,
    // fails here without any published number being involved.
    let mut functions = room();
    let count = place(7, &mut functions);
    assert_eq!(count, 6, "a `d` column is six Cartesian functions");
    let integrals = assemble(&functions[..count], &[(O, 8.0)]);
    for i in 0..count {
        assert!(
            fabs(integrals.s[i][i] - 1.0) < 1e-14,
            "component {i} self-overlap {}",
            integrals.s[i][i]
        );
    }
    for i in 1..3 {
        assert!(
            fabs(integrals.t[i][i] - integrals.t[0][0]) < 1e-14,
            "axial component {i} kinetic {} against {}",
            integrals.t[i][i],
            integrals.t[0][0]
        );
        assert!(
            fabs(integrals.v[i][i] - integrals.v[0][0]) < 1e-14,
            "axial {i}"
        );
    }
    for i in 4..6 {
        assert!(
            fabs(integrals.t[i][i] - integrals.t[3][3]) < 1e-14,
            "mixed component {i} kinetic {} against {}",
            integrals.t[i][i],
            integrals.t[3][3]
        );
        assert!(
            fabs(integrals.v[i][i] - integrals.v[3][3]) < 1e-14,
            "mixed {i}"
        );
    }
    assert!(
        fabs(integrals.t[0][0] - integrals.t[3][3]) > 0.1,
        "an axial `d` and a mixed `d` cannot have the same kinetic energy: {} and {}",
        integrals.t[0][0],
        integrals.t[3][3]
    );
    // `⟨xx|yy⟩` is not zero: the six Cartesian quadratics are not an orthogonal set, and that contamination is
    // the price of reading a `d` shell without a spherical transform.
    assert!(
        fabs(integrals.s[0][1]) > 0.1,
        "⟨xx|yy⟩ = {} — a pure five-function set would give zero",
        integrals.s[0][1]
    );
}

#[test]
fn a_d_function_is_orthogonal_to_the_p_it_shares_a_centre_with() {
    // Parity, through the contracted integrals: a quadratic is *even* in each of its own axes and a `p` is odd, so
    // `⟨p|d⟩` vanishes exactly — and `⟨s|d⟩` does **not**, because an `s` is even too. Both halves of that are
    // asserted, because the plausible wrong test here is the one written for `p` and reused for `d`, and it would
    // pass while proving nothing about the `d` shell.
    let mut functions = room();
    let sp = place(5, &mut functions);
    let d_count = place(7, &mut functions[sp..]);
    assert_eq!((sp, d_count), (4, 6));
    let integrals = assemble(&functions[..sp + d_count], &[(O, 8.0)]);
    for p in 1..4 {
        for d in sp..sp + d_count {
            assert!(
                fabs(integrals.s[p][d]) < 1e-15,
                "p[{p}]·d[{d}] = {}",
                integrals.s[p][d]
            );
            assert!(
                fabs(integrals.t[p][d]) < 1e-15,
                "p[{p}]·d[{d}] kinetic = {}",
                integrals.t[p][d]
            );
            // The potential is even as well, so it vanishes for the same reason and one step further from the
            // overlap: three operators, one parity.
            assert!(
                fabs(integrals.v[p][d]) < 1e-15,
                "p[{p}]·d[{d}] attraction = {}",
                integrals.v[p][d]
            );
        }
    }
    // And the pair that does *not* vanish: an even-over-even overlap is a number, and this is the line that fails if
    // someone "fixes" the test above by making every `s`–`d` element zero.
    assert!(
        fabs(integrals.s[0][sp]) > 0.1,
        "⟨s|d⟩ = {} — even times even is not zero",
        integrals.s[0][sp]
    );
}

#[test]
fn a_polarisation_function_cannot_raise_the_energy() {
    // The variational principle, with no published number anywhere: adding a `d` function to a basis spans a
    // strictly larger space, so the energy must fall. It falls by a little on a one-centre ion and that is the
    // point — a layer that mis-normalised the `d` shell, or that placed it on the wrong centre, can only make the
    // energy *worse*, because a badly conditioned extra function still has the old basis inside its span.
    let nuclei = [(O, 8.0)];
    let mut without = room();
    let s_count = place(3, &mut without);
    let with_d = {
        let mut functions = room();
        let s_count = place(3, &mut functions);
        let d_count = place(7, &mut functions[s_count..]);
        solve(&functions[..s_count + d_count], &nuclei, 2, 120).energy
    };
    let bare = solve(&without[..s_count], &nuclei, 2, 120).energy;
    assert!(
        with_d < bare,
        "a `d` function raised the energy: {with_d} against {bare}"
    );
    assert!(
        is_finite(with_d) && with_d < 0.0,
        "the loop did not converge: {with_d}"
    );
}

#[test]
fn a_placement_that_does_not_fit_reports_the_size_it_needed() {
    // Four functions into three slots. Truncating would leave a basis that is quietly smaller, and the energy would
    // be the only thing that knew.
    let mut out = [Function::new(&[Primitive::s(O, 1.0)], &[1.0]); 3];
    assert_eq!(
        placement(O, &element(5), &mut out),
        Err(BuildError::TooManyFunctions(4))
    );
    // The refusal says how much room it needs, in the message as well as in the variant.
    let mut said = Sink {
        bytes: [0; 64],
        len: 0,
    };
    write!(said, "{}", BuildError::TooManyFunctions(4)).expect("a fixed buffer is not full");
    assert_eq!(said.text(), "the element needs 4 functions");
    // The count is the element's own function count, so a caller can size the destination from the refusal.
    assert_eq!(element(5).functions(), 4);
}

#[test]
fn mp2_on_a_contracted_basis_is_mp2_on_the_uncontracted_one() {
    // The second consumer of the contracted integrals, and the same gate as the first: an uncontracted basis must
    // produce the same correlation energy through this path as through `gaussian_correlation`, to the last bit.
    // Anything else — a different tensor, a different electron count, a different virtual count — moves `E₂` by
    // far more than a bit, because the sum is over every occupied–virtual pair.
    // Two electrons in the occupied space, so that four of them leave something to correlate: three functions for
    // element 1 and six for element 4, which is one virtual and four.
    let nuclei = [(O, 2.0)];
    for z in [1u8, 4] {
        let mut functions = room();
        let count = place(z, &mut functions);
        let (primitives, primitives_count) = uncontracted(O, &element(z));

        let contracted = crate::mp2::contracted_correlation(&functions[..count], &nuclei, 4, 60);
        let plain =
            crate::mp2::gaussian_correlation(&primitives[..primitives_count], &nuclei, 4, 60);

        assert!(
            is_finite(contracted.e2) && contracted.e2 < 0.0,
            "Z={z}: E₂ = {}",
            contracted.e2
        );
        assert_eq!(
            contracted.e2.to_bits(),
            plain.e2.to_bits(),
            "Z={z}: {} against {}",
            contracted.e2,
            plain.e2
        );
        assert_eq!(contracted.e_hf.to_bits(), plain.e_hf.to_bits());
        assert_eq!(contracted.total().to_bits(), plain.total().to_bits());
    }
}

#[test]
fn an_atom_has_no_dipole() {
    // Parity again, in the observable rather than the energy: an atom's density is spherically symmetric, so every
    // component of `⟨r⟩` is zero. With `s` functions only this is exact by symmetry of the integrals; with `p`
    // functions in the basis it is a statement about the *occupied* orbitals, which is the part a sign error in the
    // moment matrix would break.
    for z in [1u8, 4] {
        let mut functions = room();
        let count = place(z, &mut functions);
        let nuclei = [(O, z as f64 / 2.0)];
        // One occupied orbital's worth of electrons, which is all a one-centre case can be asked for here: the
        // claim is about symmetry, not about an atom's real occupation.
        let d = super::dipole(&functions[..count], &nuclei, 2, 60);
        assert_eq!(d.nuclear, [0.0; 3], "the nucleus is at the origin");
        for axis in 0..3 {
            assert!(
                fabs(d.moment[axis]) < 1e-13,
                "Z={z}: component {axis} = {}",
                d.moment[axis]
            );
        }
    }
}

#[test]
fn a_symmetric_molecule_has_no_dipole() {
    // Two identical atoms, each with the same three-primitive `s` basis, at ±1.4 bohr on the x axis — the shape
    // hydrogen has. The molecule's density is symmetric under x → −x, so the x moment is zero and so are the
    // others. A contraction that mixed the two centres' coefficients, or a moment matrix that dropped a
    // coefficient, shows up here as a moment of order the bond length rather than of order rounding.
    let mut half = room();
    let count = place(1, &mut half);
    let mut functions = [Function::new(&[Primitive::s(O, 1.0)], &[1.0]); MAX_FUNCTIONS];
    let mut total = 0;
    for sign in [-1.0, 1.0] {
        for function in &half[..count] {
            functions[total] = shift(function, [sign * 1.4, 0.0, 0.0]);
            total += 1;
        }
    }
    let nuclei = [([-1.4, 0.0, 0.0], 1.0), ([1.4, 0.0, 0.0], 1.0)];
    let d = super::dipole(&functions[..total], &nuclei, 2, 60);
    for axis in 0..3 {
        assert!(
            fabs(d.moment[axis]) < 1e-12,
            "component {axis} = {} (electronic {:?}, nuclear {:?})",
            d.moment[axis],
            d.electronic,
            d.nuclear
        );
    }
}

#[test]
fn the_dipole_of_a_neutral_molecule_does_not_depend_on_the_origin() {
    // A half-ionised pair — charges 1.5 and 0.5, two electrons — is neutral and lopsided, so the moment is not
    // zero and each half of it moves with the origin while only the sum may not. This is the gate that catches a
    // term built from an absolute position where a difference was meant.
    let separation = 1.7;
    let nuclei = [([0.0, 0.0, 0.0], 1.5), ([separation, 0.0, 0.0], 0.5)];
    let mut first = room();
    let count = place(1, &mut first);
    let mut functions = [Function::new(&[Primitive::s(O, 1.0)], &[1.0]); MAX_FUNCTIONS];
    functions[..count].copy_from_slice(&first[..count]);
    let mut at = count;
    for function in &first[..count] {
        functions[at] = shift(function, [separation, 0.0, 0.0]);
        at += 1;
    }
    let here = super::dipole(&functions[..at], &nuclei, 2, 60);
    assert!(
        fabs(here.moment[0]) > 0.1,
        "the test needs a moment it can see: {:?}",
        here.moment
    );

    // The same molecule, moved by an arbitrary vector. The functions move with it, and so do the nuclei.
    let offset = [1.3, -2.1, 0.4];
    let mut moved = [Function::new(&[Primitive::s(O, 1.0)], &[1.0]); MAX_FUNCTIONS];
    for k in 0..at {
        moved[k] = shift(&functions[k], offset);
    }
    for k in 0..at {
        moved[k] = shift(&functions[k], offset);
    }
    let mut moved_nuclei = [([0.0; 3], 0.0); 2];
    for (index, (centre, charge)) in nuclei.iter().enumerate() {
        moved_nuclei[index] = (
            [
                centre[0] + offset[0],
                centre[1] + offset[1],
                centre[2] + offset[2],
            ],
            *charge,
        );
    }
    let there = super::dipole(&moved[..at], &moved_nuclei, 2, 60);

    // Each half moved, so the halves are not the same numbers ...
    assert!(
        fabs(there.nuclear[0] - here.nuclear[0]) > 0.1,
        "the nuclear half did not move: {:?} against {:?}",
        there.nuclear,
        here.nuclear
    );
    // ... and the molecule's moment did not.
    for axis in 0..3 {
        assert!(
            fabs(there.moment[axis] - here.moment[axis]) < 1e-9,
            "component {axis}: {} here, {} there",
            here.moment[axis],
            there.moment[axis]
        );
    }
    assert!(
        fabs(there.magnitude() - here.magnitude()) < 1e-9,
        "magnitude {} against {}",
        here.magnitude(),
        there.magnitude()
    );
}

#[test]
fn a_minimum_known_exactly_is_found_to_the_tolerance() {
    // Two surfaces with minima this file can write down: an axis-aligned quadratic and a coupled one, where
    // coordinate descent has to work for its answer because moving either coordinate alone does not take you
    // straight to the bottom. A search that returned its starting point, or the bracket's midpoint, fails here
    // and passes nothing.
    let quadratic = |p: [f64; 2]| (p[0] - 0.3) * (p[0] - 0.3) + 2.0 * (p[1] + 0.7) * (p[1] + 0.7);
    let (at, value) = minimise(quadratic, [2.0, 2.0], [[-3.0, 3.0], [-3.0, 3.0]], 1e-12).unwrap();
    assert!(fabs(at[0] - 0.3) < 1e-9, "x = {}", at[0]);
    assert!(fabs(at[1] + 0.7) < 1e-9, "y = {}", at[1]);
    assert!((0.0..1e-18).contains(&value), "value {}", value);

    let coupled = |p: [f64; 2]| {
        let (x, y) = (p[0] - 0.1, p[1] - 0.2);
        x * x + y * y + 1.2 * x * y
    };
    let (at, _) = minimise(coupled, [-1.0, 1.0], [[-3.0, 3.0], [-3.0, 3.0]], 1e-12).unwrap();
    assert!(fabs(at[0] - 0.1) < 1e-9, "x = {}", at[0]);
    assert!(fabs(at[1] - 0.2) < 1e-9, "y = {}", at[1]);
}

#[test]
fn a_minimum_on_the_edge_of_the_bracket_is_refused() {
    // A monotone surface has no interior minimum, and a search that returns the bracket's edge would report a
    // geometry that is really the caller's assumption. The refusal is the answer.
    let monotone = |p: [f64; 2]| p[0] + 2.0 * p[1];
    assert_eq!(
        minimise(monotone, [0.0, 0.0], [[-3.0, 3.0], [-3.0, 3.0]], 1e-10),
        None
    );
}

#[test]
fn a_curved_valley_is_found_too() {
    // A surface that is not quadratic in either coordinate and has two minima: `(x² − 1)² + ½(y − x)²` is
    // smallest at `x = y = ±1`. Which of the two a descent reaches depends on where it starts, so the test asserts
    // the *pair* rather than a branch — and either branch is a correct answer to the question asked.
    let valley = |p: [f64; 2]| {
        let x = p[0];
        let (a, b) = (x * x - 1.0, p[1] - x);
        a * a + 0.5 * b * b
    };
    let (at, value) = minimise(valley, [0.2, -0.5], [[-2.0, 2.0], [-2.0, 2.0]], 1e-10).unwrap();
    assert!(fabs(fabs(at[0]) - 1.0) < 1e-6, "x = {}", at[0]);
    assert!(
        fabs(at[1] - at[0]) < 1e-6,
        "y = {} against x = {}",
        at[1],
        at[0]
    );
    assert!(value < 1e-12, "value {}", value);
}

/// The functions a set of sites builds, the nuclei, and how many functions there are.
type Molecule = ([Function; MAX_FUNCTIONS], [([f64; 3], f64); 3], usize);

/// A molecule built from the test document: `(z, position, charge)` triples, in the order given.
///
/// A gradient needs a geometry it can move, which is why this helper exists separately from `place`, whose whole job
/// is one element at the origin.
fn molecule(sites: &[(u8, [f64; 3], f64)]) -> Molecule {
    let mut functions = room();
    let mut nuclei = [([0.0; 3], 0.0); 3];
    let mut written = 0;
    for (index, &(z, position, charge)) in sites.iter().enumerate() {
        nuclei[index] = (position, charge);
        let mut here = room();
        let count = placement(position, &element(z), &mut here).expect("room for an element");
        functions[written..written + count].copy_from_slice(&here[..count]);
        written += count;
    }
    (functions, nuclei, written)
}

/// Every component of `∂E/∂R` against a central difference of the energy `solve` reports.
///
/// This is the rung's gate, and the choice of oracle is the point of it. The *obvious* oracle — hold the density
/// fixed and differentiate the energy functional — cannot see the term that took this file longest to find. A
/// converged reference's orbitals are stationary at fixed geometry, but the basis they are expanded in moves with the
/// nuclei, and differentiating `CᵀSC = 1` turns that into a surface term `−Tr(W Ṡ)`, `W_pq = 2 Σ_i ε_i C_pi C_qi`,
/// with no counterpart in a frozen-density quotient. At water's geometry that term is `0.31 Ha/bohr` where the whole
/// oxygen force is `0.06`: freezing the density would have certified a gradient that is wrong by five times the
/// answer. So the quotient here is of `solve`'s own energy, with the functions moved to where the nuclei went, and
/// nothing is held fixed.
///
/// `h = 5e-4` bohr leaves the truncation error near `1e-7` and the SCF's own convergence is `1e-11`, so the quotient
/// is good to `~1e-8`; the tolerance asks for `1e-6` Ha/bohr on gradients of order `1e-1`. The gate is there to catch
/// a *wrong* derivative — this algebra is wrong by percent, or by a dropped term the size of the whole answer, never
/// by parts per million.
fn gradient_against_difference_quotient(sites: &[(u8, [f64; 3], f64)], electrons: usize) {
    let (functions, nuclei, count) = molecule(sites);
    gradient_against_difference_quotient_for(
        &functions[..count],
        &nuclei[..sites.len()],
        electrons,
    );
}

/// The same gate for a molecule handed over as functions and nuclei.
fn gradient_against_difference_quotient_for(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
) {
    let mut analytic = [[0.0; 3]; 3];
    let solution = gradient(functions, nuclei, electrons, 200, &mut analytic);
    assert!(
        solution.stationarity < 1e-8,
        "the reference is not stationary: {}",
        solution.stationarity
    );

    let step = 5e-4;
    let mut largest = 0.0;
    for nucleus in 0..nuclei.len() {
        for axis in 0..3 {
            let mut plus = nuclei.to_vec();
            plus[nucleus].0[axis] += step;
            let mut minus = nuclei.to_vec();
            minus[nucleus].0[axis] -= step;
            let (above, below) = (
                shifted_molecule(functions, &plus),
                shifted_molecule(functions, &minus),
            );
            let quotient = (solve(&above[..functions.len()], &plus, electrons, 200).energy
                - solve(&below[..functions.len()], &minus, electrons, 200).energy)
                / (2.0 * step);
            assert!(
                fabs(analytic[nucleus][axis] - quotient) < 1e-6,
                "∂E/∂R[{nucleus}][{axis}] = {} analytic, {quotient} by difference",
                analytic[nucleus][axis]
            );
            largest = fmax(largest, fabs(quotient));
        }
    }
    // And it is not a table of zeros agreeing with a table of zeros.
    assert!(largest > 1e-2, "every component of the gradient vanished");
}

/// Six components against a difference quotient, on molecules whose second centre carries an `sp` shell — so the
/// derivative of a `p` function, the one with a minus term in the shift identity, is inside the sum.
#[test]
fn the_analytic_gradient_is_the_difference_quotient() {
    gradient_against_difference_quotient(
        &[(3u8, [0.0, 0.0, 0.0], 2.0), (5, [0.0, 0.0, 1.4], 1.0)],
        4,
    );
    gradient_against_difference_quotient(
        &[(3u8, [0.0, 0.0, 0.0], 1.0), (3, [0.0, 0.0, 1.4], 1.0)],
        2,
    );
    // Off axis, so that no component is zero for a symmetry reason and a derivative taken along the wrong axis shows.
    gradient_against_difference_quotient(
        &[(3u8, [0.1, -0.2, 0.3], 2.0), (5, [1.1, 0.9, -0.4], 1.0)],
        4,
    );
}

/// A symmetric molecule: equal and opposite forces, along the bond, pushing the nuclei apart.
#[test]
fn a_symmetric_molecule_feels_equal_and_opposite_forces_along_its_bond() {
    let (functions, nuclei, count) =
        molecule(&[(3u8, [0.0, 0.0, 0.0], 1.0), (3, [0.0, 0.0, 1.4], 1.0)]);
    let mut analytic = [[0.0; 3]; 3];
    gradient(&functions[..count], &nuclei[..2], 2, 200, &mut analytic);
    for axis in 0..3 {
        assert!(
            fabs(analytic[0][axis] + analytic[1][axis]) < 1e-12,
            "axis {axis}: {} and {} do not cancel",
            analytic[0][axis],
            analytic[1][axis]
        );
    }
    assert!(
        fabs(analytic[0][0]) < 1e-12 && fabs(analytic[0][1]) < 1e-12,
        "a force perpendicular to the bond: {} {}",
        analytic[0][0],
        analytic[0][1]
    );
    assert!(
        analytic[0][2] < 0.0 && analytic[1][2] > 0.0,
        "the force points inward: {} {}",
        analytic[0][2],
        analytic[1][2]
    );
}

#[test]
fn a_rigid_translation_moves_no_energy_so_the_gradients_sum_to_zero() {
    // The strongest cheap statement in the file: translating every nucleus rigidly cannot change the energy, so the
    // three components of the gradient must cancel exactly. It catches a derivative that is right in magnitude and
    // attached to the wrong centre — the failure mode a per-centre difference quotient cannot see.
    let sites = [
        (5u8, [0.0, 0.0, 0.0], 2.0),
        (3, [0.0, 0.0, 1.4], 1.0),
        (3, [0.9, 0.2, -0.4], 1.0),
    ];
    let (functions, nuclei, count) = molecule(&sites);
    let mut analytic = [[0.0; 3]; 3];
    gradient(&functions[..count], &nuclei[..3], 6, 80, &mut analytic);
    for axis in 0..3 {
        let total = analytic[0][axis] + analytic[1][axis] + analytic[2][axis];
        assert!(
            fabs(total) < 1e-10,
            "the {axis} component sums to {total}, not zero"
        );
    }
    // And it is not a set of zeros: at least one nucleus is being pulled somewhere.
    let mut largest = 0.0;
    for row in analytic.iter().take(3) {
        for &value in row.iter() {
            largest = fmax(largest, fabs(value));
        }
    }
    assert!(largest > 1e-2, "every gradient component vanished");
}

#[test]
fn a_gradient_rotates_with_the_molecule() {
    // A rotation is a different view of the same physics: the gradient vector at each nucleus must rotate with the
    // geometry, component for component. Nothing about the algebra guarantees this — the derivative is taken along
    // `x`, `y` and `z` separately — so it is a check on the whole chain including the normalisation ratios.
    let sites = [(3u8, [0.0, 0.0, 0.0], 2.0), (5, [1.1, 0.3, 0.0], 1.0)];
    let (functions, nuclei, count) = molecule(&sites);
    let mut before = [[0.0; 3]; 3];
    gradient(&functions[..count], &nuclei[..2], 4, 80, &mut before);

    let (cosine, sine) = sin_cos(0.7);
    let rotate = |v: [f64; 3]| {
        [
            cosine * v[0] - sine * v[1],
            sine * v[0] + cosine * v[1],
            v[2],
        ]
    };
    let rotated_sites = [(3u8, rotate(sites[0].1), 2.0), (5, rotate(sites[1].1), 1.0)];
    let (functions, nuclei, count) = molecule(&rotated_sites);
    let mut after = [[0.0; 3]; 3];
    gradient(&functions[..count], &nuclei[..2], 4, 80, &mut after);

    for nucleus in 0..2 {
        let expected = rotate(before[nucleus]);
        for (axis, want) in expected.iter().enumerate() {
            assert!(
                fabs(after[nucleus][axis] - want) < 1e-10,
                "nucleus {nucleus} axis {axis}: {} against {}",
                after[nucleus][axis],
                want
            );
        }
    }
}

#[test]
fn an_atom_has_no_gradient() {
    // One nucleus, and nothing to be attracted to: every component must be zero. It is the case where a sign error
    // in the nuclear-repulsion term would show up as a non-zero force on a lone atom.
    let (functions, nuclei, count) = molecule(&[(5u8, [0.1, -0.2, 0.3], 8.0)]);
    let mut analytic = [[0.0; 3]; 1];
    gradient(&functions[..count], &nuclei[..1], 2, 80, &mut analytic);
    for axis in 0..3 {
        assert!(
            fabs(analytic[0][axis]) < 1e-12,
            "an atom is pulled by {} on axis {axis}",
            analytic[0][axis]
        );
    }
}

/// The same functions, moved to sit on `nuclei` — what a geometry step means for a gradient.
fn shifted_molecule(
    functions: &[Function],
    nuclei: &[([f64; 3], f64)],
) -> [Function; MAX_FUNCTIONS] {
    let mut moved = room();
    for (index, function) in functions.iter().enumerate() {
        let centre = function.centre();
        let mut best = f64::INFINITY;
        let mut delta = [0.0; 3];
        for &(position, _) in nuclei {
            let mut squared = 0.0;
            for axis in 0..3 {
                let d = centre[axis] - position[axis];
                squared += d * d;
            }
            if squared < best {
                best = squared;
                delta = [
                    position[0] - centre[0],
                    position[1] - centre[1],
                    position[2] - centre[2],
                ];
            }
        }
        moved[index] = shift(function, delta);
    }
    moved
}

/// The shift identity, on its own: `∂_A g` built from Hermite neighbours against a difference quotient of the same
/// overlap.
///
/// Everything else in the gradient is bookkeeping around this one relation — `∂/∂A_x` taking a function's Hermite
/// index down by one and up by one, with the normalisation ratios `2√α/√(2i−1)` and `2α·√(2i+1)/(2√α)`. A wrong
/// ratio is a constant factor on a force, which a per-centre difference quotient reports as a plausible number, so it
/// is gated here at the smallest size the algebra comes in: one function moving, the other held still.
#[test]
fn the_shift_identity_moves_a_function_the_way_a_difference_quotient_does() {
    let partners = [
        Function::new(&[Primitive::s(O, 0.9)], &[1.0]),
        Function::new(&[Primitive::p(O, 0.7, 1)], &[1.0]),
        Function::new(&[Primitive::s(O, 2.0), Primitive::s(O, 0.6)], &[0.5, 0.8]),
    ];
    let still = Function::new(&[Primitive::s([0.4, 0.2, -0.1], 1.1)], &[1.0]);
    let contraction_overlap = |a: &Function, b: &Function| {
        let mut total = 0.0;
        for i in 0..a.count() {
            for j in 0..b.count() {
                total +=
                    a.coefficient(i) * b.coefficient(j) * overlap(a.primitive(i), b.primitive(j));
            }
        }
        total
    };
    for moving in partners {
        for axis in 0..3 {
            let step = 1e-6;
            let mut ahead = [0.0; 3];
            ahead[axis] = step;
            let mut behind = [0.0; 3];
            behind[axis] = -step;
            let quotient = (contraction_overlap(&shift(&moving, ahead), &still)
                - contraction_overlap(&shift(&moving, behind), &still))
                / (2.0 * step);
            let (terms, count) = derivative_terms(&moving, axis);
            let mut analytic = 0.0;
            for &(coefficient, shifted) in terms.iter().take(count) {
                for j in 0..still.count() {
                    analytic +=
                        coefficient * still.coefficient(j) * overlap(&shifted, still.primitive(j));
                }
            }
            assert!(
                fabs(analytic - quotient) < 1e-8,
                "axis {axis}: {analytic} analytic, {quotient} by difference"
            );
        }
    }
}

#[test]
fn the_force_finds_what_the_descent_finds_and_sooner() {
    // The two searches on the same coupled quadratic, which is the surface coordinate descent is worst at: moving
    // either coordinate alone does not go to the bottom, so the descent pays a geometric factor per sweep. Both
    // must land on the same point, and the one that reads a gradient must need far fewer evaluations to do it —
    // counted, because "fewer" is the whole reason to carry a derivative around.
    let coupled = |p: [f64; 2]| {
        let (x, y) = (p[0] - 0.1, p[1] - 0.2);
        x * x + y * y + 1.2 * x * y
    };
    let slope = |p: [f64; 2]| {
        let (x, y) = (p[0] - 0.1, p[1] - 0.2);
        [2.0 * x + 1.2 * y, 2.0 * y + 1.2 * x]
    };
    let bracket = [[-3.0, 3.0], [-3.0, 3.0]];

    let counted = Cell::new(0);
    let (by_descent, _) = minimise(
        |p| {
            counted.set(counted.get() + 1);
            coupled(p)
        },
        [-1.0, 1.0],
        bracket,
        1e-12,
    )
    .unwrap();
    let descent_calls = counted.get();

    let counted = Cell::new(0);
    let (by_force, _) = minimise_by_gradient(
        |p| {
            counted.set(counted.get() + 1);
            (coupled(p), slope(p))
        },
        [-1.0, 1.0],
        bracket,
        1e-12,
    )
    .unwrap();
    let force_calls = counted.get();

    for axis in 0..2 {
        assert!(
            fabs(by_force[axis] - by_descent[axis]) < 1e-9,
            "axis {axis}: {} by force, {} by descent",
            by_force[axis],
            by_descent[axis]
        );
    }
    assert!(
        force_calls * 32 < descent_calls,
        "{force_calls} gradient evaluations against {descent_calls} energies is not the win this is for"
    );
}

#[test]
fn a_quadratic_comes_out_in_a_handful_of_steps() {
    // Five: the point, the two evaluations that measure the curvature along each axis, the step those two make exact
    // — this surface's Hessian is diagonal, so the estimate *is* the Hessian — and the point that reports a zero
    // gradient. From the identity it was nine, all of them zigzag corrections: the same search, six evaluations
    // poorer, for want of one number about the units. Tightly enough that a search ignoring its gradient, or
    // resetting to the identity every step, cannot pass.
    let quadratic = |p: [f64; 2]| {
        (
            (p[0] - 0.3) * (p[0] - 0.3) + 2.0 * (p[1] + 0.7) * (p[1] + 0.7),
            [2.0 * (p[0] - 0.3), 4.0 * (p[1] + 0.7)],
        )
    };
    let counted = Cell::new(0);
    let (at, value) = minimise_by_gradient(
        |p| {
            counted.set(counted.get() + 1);
            quadratic(p)
        },
        [2.0, 2.0],
        [[-3.0, 3.0], [-3.0, 3.0]],
        1e-12,
    )
    .unwrap();
    assert!(fabs(at[0] - 0.3) < 1e-9, "x = {}", at[0]);
    assert!(fabs(at[1] + 0.7) < 1e-9, "y = {}", at[1]);
    assert!((0.0..1e-18).contains(&value), "value {value}");
    assert!(
        counted.get() <= 6,
        "{} evaluations for a quadratic",
        counted.get()
    );
}

#[test]
fn a_curved_valley_is_found_by_the_force_too() {
    // The same non-quadratic surface the descent is gated on, through the gradient: `(x² − 1)² + ½(y − x)²`, whose
    // minima are `x = y = ±1` and whose gradient is written out rather than approximated, so a sign error in it is a
    // failure and not a slower walk.
    let valley = |p: [f64; 2]| {
        let x = p[0];
        let (a, b) = (x * x - 1.0, p[1] - x);
        (a * a + 0.5 * b * b, [4.0 * x * a - b, b])
    };
    let (at, value) =
        minimise_by_gradient(valley, [0.2, -0.5], [[-2.0, 2.0], [-2.0, 2.0]], 1e-10).unwrap();
    assert!(fabs(fabs(at[0]) - 1.0) < 1e-6, "x = {}", at[0]);
    assert!(
        fabs(at[1] - at[0]) < 1e-6,
        "y = {} against x = {}",
        at[1],
        at[0]
    );
    assert!(value < 1e-12, "value {value}");
}

#[test]
fn a_minimum_on_the_edge_is_refused_with_a_gradient_too() {
    // The same refusal as `minimise`'s, on a surface whose minimum is the bracket's corner: the answer is not the
    // corner, it is that the caller's bracket was wrong.
    let monotone = |p: [f64; 2]| (p[0] + 2.0 * p[1], [1.0, 2.0]);
    assert_eq!(
        minimise_by_gradient(monotone, [0.0, 0.0], [[-3.0, 3.0], [-3.0, 3.0]], 1e-10),
        None
    );
}

#[test]
fn a_gradient_that_points_the_wrong_way_is_refused_rather_than_followed() {
    // The gate on the gate. A negated gradient is the shape a sign error in a force takes, and a search that
    // followed it would report the point it climbed to as a minimum. It is refused because no step along the
    // direction lowers the value — which is exactly the information a sign error should produce.
    let hill = |p: [f64; 2]| {
        let (x, y) = (p[0] - 0.4, p[1] + 0.2);
        (x * x + y * y, [-2.0 * x, -2.0 * y])
    };
    assert_eq!(
        minimise_by_gradient(hill, [2.0, 2.0], [[-3.0, 3.0], [-3.0, 3.0]], 1e-12),
        None
    );
}

#[test]
fn a_coordinate_the_surface_does_not_depend_on_is_left_where_it_was() {
    // The behaviour `minimise` already has, for the same reason: a symmetric molecule's angle has every point as a
    // minimum, so the answer is the caller's own coordinate, not whatever the search wandered into.
    let flat_in_y = |p: [f64; 2]| ((p[0] - 0.5) * (p[0] - 0.5), [2.0 * (p[0] - 0.5), 0.0]);
    let (at, _) =
        minimise_by_gradient(flat_in_y, [2.0, 0.7], [[-3.0, 3.0], [-3.0, 3.0]], 1e-12).unwrap();
    assert!(fabs(at[0] - 0.5) < 1e-9, "x = {}", at[0]);
    assert!(at[1] == 0.7, "y moved to {}", at[1]);
}

#[test]
fn a_scan_walks_the_line_the_algebra_names() {
    // The strongest thing a constrained search can be checked against: on a coupled quadratic the whole relaxed path
    // is closed form. `∂/∂x = 2u + 1.2v` with `u = x − 0.1`, `v = y − 0.2`, so the minimum in `y` at a held `x` sits
    // at `v = −0.6u` — every point of the scan, not just the end of it.
    let surface = |p: [f64; 2]| {
        let (u, v) = (p[0] - 0.1, p[1] - 0.2);
        (
            u * u + v * v + 1.2 * u * v,
            [2.0 * u + 1.2 * v, 2.0 * v + 1.2 * u],
        )
    };
    let along = [-1.0, -0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 1.0];
    let mut out = [[0.0; 2]; 9];
    let relaxed = scan(
        surface,
        [0.0, 0.0],
        [[-3.0, 3.0], [-3.0, 3.0]],
        1e-12,
        0,
        &along,
        &mut out,
    );
    assert_eq!(relaxed, along.len(), "{relaxed} of {} relaxed", along.len());
    for (point, &held) in out.iter().zip(&along) {
        assert!(
            point[0] == held,
            "the scanned coordinate moved to {}",
            point[0]
        );
        let expected = 0.2 - 0.6 * (held - 0.1);
        assert!(
            fabs(point[1] - expected) < 1e-8,
            "at x = {held} the relaxed y is {} against the algebra's {expected}",
            point[1]
        );
    }
}

#[test]
fn a_scan_through_the_free_minimum_arrives_at_it() {
    // The scan held at the free search's own coordinate has to relax to the free search's other coordinate — the
    // consistency that makes a scan a curve through the same surface rather than a second, differently-tuned search.
    let surface = |p: [f64; 2]| {
        let (u, v) = (p[0] - 0.1, p[1] - 0.2);
        (
            u * u + v * v + 1.2 * u * v,
            [2.0 * u + 1.2 * v, 2.0 * v + 1.2 * u],
        )
    };
    let bracket = [[-3.0, 3.0], [-3.0, 3.0]];
    let (free, free_energy) = minimise_by_gradient(surface, [-1.0, 1.0], bracket, 1e-12).unwrap();
    let mut out = [[0.0; 2]; 1];
    assert_eq!(
        scan(surface, [0.0, 0.0], bracket, 1e-12, 0, &[free[0]], &mut out),
        1
    );
    assert!(
        fabs(out[0][1] - free[1]) < 1e-9,
        "y = {} against {}",
        out[0][1],
        free[1]
    );
    let (energy_at_scan, _) = surface(out[0]);
    assert!(
        fabs(energy_at_scan - free_energy) < 1e-12,
        "{energy_at_scan} against {free_energy}"
    );
}

#[test]
fn a_scan_stops_rather_than_clipping_a_refused_point() {
    // A value sitting on the bracket edge is the refusal one relaxation would make, and a scan reports it by being
    // short: the remaining slots keep the caller's own contents, so a clipped point cannot be mistaken for a relaxed
    // one. The sentinel here is a geometry the surface could never produce.
    let surface = |p: [f64; 2]| {
        let (x, y) = (p[0] - 0.1, p[1] - 0.2);
        (x * x + y * y, [2.0 * x, 2.0 * y])
    };
    let mut out = [[9.0; 2]; 2];
    let relaxed = scan(
        surface,
        [0.0, 0.0],
        [[-3.0, 3.0], [-3.0, 3.0]],
        1e-2,
        0,
        &[0.5, 3.0],
        &mut out,
    );
    assert_eq!(relaxed, 1, "the scan did not stop at the edge");
    assert!(out[0][0] == 0.5, "the first point moved to {}", out[0][0]);
    assert!(
        out[1] == [9.0; 2],
        "the refused slot was written: {:?}",
        out[1]
    );
}

#[test]
fn a_curvature_comes_out_as_the_matrix_the_surface_has() {
    // A quadratic's second difference of a *gradient* is exact, so this is not a tolerance question: the surface's
    // matrix is `[[2, 1.2], [1.2, 2]]` everywhere and the instrument has to say so. The off-diagonal is the element
    // that exercises the symmetrisation — it is computed twice, from each axis, and averaged.
    let surface = |p: [f64; 2]| {
        let (u, v) = (p[0] - 0.1, p[1] - 0.2);
        (
            u * u + v * v + 1.2 * u * v,
            [2.0 * u + 1.2 * v, 2.0 * v + 1.2 * u],
        )
    };
    let matrix = curvature(surface, [0.4, -0.9], 1e-3);
    assert!(fabs(matrix[0][0] - 2.0) < 1e-9, "H00 = {}", matrix[0][0]);
    assert!(fabs(matrix[1][1] - 2.0) < 1e-9, "H11 = {}", matrix[1][1]);
    assert!(fabs(matrix[0][1] - 1.2) < 1e-9, "H01 = {}", matrix[0][1]);
    assert!(matrix[0][1] == matrix[1][0], "the matrix is not symmetric");
}

#[test]
fn a_curvature_tells_a_hill_from_a_trough_and_from_a_ridge() {
    // Sylvester's criterion, and the degenerate case with it: a surface flat in one coordinate has a zero
    // eigenvalue, which is a determinant of zero rather than a small number, and a hill has negative curvature with a
    // positive determinant. An instrument that reported magnitudes would pass the first test and fail these.
    let hill = |p: [f64; 2]| {
        let (u, v) = (p[0] - 0.4, p[1] + 0.2);
        (-(u * u + v * v), [-2.0 * u, -2.0 * v])
    };
    let down = curvature(hill, [0.0, 0.0], 1e-3);
    assert!(down[0][0] < 0.0 && down[1][1] < 0.0, "{down:?}");
    assert!(
        down[0][0] * down[1][1] - down[0][1] * down[1][0] > 0.0,
        "{down:?}"
    );

    let ridge = |p: [f64; 2]| ((p[0] - 0.5) * (p[0] - 0.5), [2.0 * (p[0] - 0.5), 0.0]);
    let flat = curvature(ridge, [0.0, 0.7], 1e-3);
    assert!(fabs(flat[0][0] - 2.0) < 1e-9, "H00 = {}", flat[0][0]);
    assert!(
        fabs(flat[0][0] * flat[1][1] - flat[0][1] * flat[1][0]) < 1e-12,
        "the ridge's determinant is {}",
        flat[0][0] * flat[1][1] - flat[0][1] * flat[1][0]
    );
}

#[test]
fn a_chain_of_springs_has_the_matrix_its_algebra_has_and_a_translation_in_it() {
    // Three nuclei on a line, two harmonic bonds, and the Hessian is written down by hand from the gradient below: it
    // is a quadratic, so a central difference of a gradient is exact up to the rounding of a difference of two
    // numbers of order `step · k` — nine orders below the matrix. The null direction is the point — displacing the
    // whole chain cannot change the energy — and it is the property the molecule's gate leans on.
    let stiffness = 3.0;
    let rest = 1.0;
    let slope = |p: &[[f64; 3]; 3]| {
        let (first, second, third) = (p[0][0], p[1][0], p[2][0]);
        let (u, v) = (second - first - rest, third - second - rest);
        [
            [-stiffness * u, 0.0, 0.0],
            [stiffness * u - stiffness * v, 0.0, 0.0],
            [stiffness * v, 0.0, 0.0],
        ]
    };
    let at = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]];
    let mut matrix = [[[[0.0; 3]; 3]; 3]; 3];
    curvature_cartesian(slope, &at, 1e-3, &mut matrix);
    let expected = [[3.0, -3.0, 0.0], [-3.0, 6.0, -3.0], [0.0, -3.0, 3.0]];
    for (row, line) in expected.iter().enumerate() {
        for (column, &want) in line.iter().enumerate() {
            assert!(
                fabs(matrix[row][0][column][0] - want) < 1e-9,
                "H[{row}][{column}] = {} against {want}",
                matrix[row][0][column][0]
            );
        }
    }
    // The uniform translation, in the only component that is not flat.
    let mut quadratic = 0.0;
    for line in &matrix {
        for displacement in line {
            quadratic += displacement[0][0];
        }
    }
    assert!(
        fabs(quadratic) < 1e-9,
        "a translation costs {quadratic} Ha/bohr²"
    );
}

#[test]
fn a_spring_has_one_frequency_and_five_directions_that_are_not_motion() {
    // Two nuclei and one harmonic bond, `E = ½k(x₂ − x₁)²`, so the Hessian is written down rather than differenced.
    // The mass-weighted problem then has a closed form, `ω² = k(1/m₁ + 1/m₂) = k/μ`, and five zeros beside it
    // because a diatomic in three dimensions can translate three ways and turn two. Twenty orders separate a zero
    // from a real number here, so this is a test of the weighting and the eigensolver, not of a tolerance.
    let stiffness = 0.4;
    let masses = [12.0, 16.0];
    let mut hessian = [[[[0.0; 3]; 2]; 3]; 2];
    hessian[0][0][0][0] = stiffness;
    hessian[0][0][1][0] = -stiffness;
    hessian[1][0][0][0] = -stiffness;
    hessian[1][0][1][0] = stiffness;
    let mut spectrum = [0.0; 6];
    assert_eq!(modes(&hessian, &masses, &mut spectrum), 6);
    let reduced = masses[0] * masses[1] / (masses[0] + masses[1]);
    let want = stiffness / reduced;
    assert!(
        fabs(spectrum[5] / want - 1.0) < 1e-12,
        "ω² = {} against the closed form {want}",
        spectrum[5]
    );
    for (index, &value) in spectrum[..5].iter().enumerate() {
        assert!(
            fabs(value) < 1e-14 * want,
            "mode {index} is {value}, which is not a zero against {want}"
        );
    }
}

#[test]
fn the_masses_enter_as_a_square_root_and_not_as_a_square() {
    // The same bond with the heavy nucleus doubled. `ω² = k/μ` says the ratio must be `μ/μ'`, and a weighting by
    // `1/(m_i m_j)` rather than `1/√(m_i m_j)` would move it by that ratio *squared* — which is the mistake worth a
    // gate, because a spectrum is read against a spectrum and both numbers look like frequencies either way.
    let stiffness = 0.4;
    let mut hessian = [[[[0.0; 3]; 2]; 3]; 2];
    hessian[0][0][0][0] = stiffness;
    hessian[0][0][1][0] = -stiffness;
    hessian[1][0][0][0] = -stiffness;
    hessian[1][0][1][0] = stiffness;
    let lighter = [12.0, 16.0];
    let heavier = [12.0, 32.0];
    let mut first = [0.0; 6];
    let mut second = [0.0; 6];
    modes(&hessian, &lighter, &mut first);
    modes(&hessian, &heavier, &mut second);
    let reduced = |m: [f64; 2]| m[0] * m[1] / (m[0] + m[1]);
    let (mu, mu_heavy) = (reduced(lighter), reduced(heavier));
    assert!(
        fabs(second[5] / first[5] - mu / mu_heavy) < 1e-12,
        "the doubled mass moved ω² by {} and the closed form by {}",
        second[5] / first[5],
        mu / mu_heavy
    );
}

#[test]
fn the_bond_may_point_anywhere_and_the_spectrum_may_not_notice() {
    // A spring along `x` is the one direction that cannot tell the Hessian's index order from any other: only one
    // component is nonzero, so `[α][component][β][other]` and `[α][β][component][other]` are the same matrix. Put
    // the same spring along `(1, 1, 1)/√3` — every block populated, every component coupled — and the spectrum has
    // to be the same oscillator, `k/μ`, with the same five zeros. This is the gate on the ordering, and it is the one
    // that a real molecule cannot give, because no bond points along all three axes at once.
    let stiffness = 0.7;
    let masses = [1.0, 4.0];
    let unit = 1.0 / sqrt(3.0);
    let direction = [unit, unit, unit];
    let mut hessian = [[[[0.0; 3]; 2]; 3]; 2];
    for (alpha, block) in hessian.iter_mut().enumerate() {
        for (component, line) in block.iter_mut().enumerate() {
            for (beta, other_block) in line.iter_mut().enumerate() {
                for (other, entry) in other_block.iter_mut().enumerate() {
                    let sign = if alpha == beta { 1.0 } else { -1.0 };
                    *entry = sign * stiffness * direction[component] * direction[other];
                }
            }
        }
    }
    let mut spectrum = [0.0; 6];
    modes(&hessian, &masses, &mut spectrum);
    let reduced = masses[0] * masses[1] / (masses[0] + masses[1]);
    let want = stiffness / reduced;
    assert!(
        fabs(spectrum[5] / want - 1.0) < 1e-12,
        "ω² = {} against the closed form {want}",
        spectrum[5]
    );
    for (index, &value) in spectrum[..5].iter().enumerate() {
        assert!(fabs(value) < 1e-14 * want, "mode {index} is {value}");
    }
}

#[test]
fn three_coordinates_find_the_minimum_two_of_them_cannot_describe() {
    // The point of the refactor: the same search, with three numbers instead of two, on a surface whose answer is
    // closed form. `u = x − 1`, `v = y + 2`, `w = z − 0.5`, and the cross terms are chosen so the minimum is still
    // at `u = v = w = 0` — a coupled surface whose *answer* needs no solver, which is what makes it an oracle rather
    // than a second implementation.
    let surface = |p: [f64; 3]| {
        let (u, v, w) = (p[0] - 1.0, p[1] + 2.0, p[2] - 0.5);
        u * u + v * v + w * w + 0.5 * u * v + 0.3 * v * w
    };
    let slope = |p: [f64; 3]| {
        let (u, v, w) = (p[0] - 1.0, p[1] + 2.0, p[2] - 0.5);
        [
            2.0 * u + 0.5 * v,
            2.0 * v + 0.5 * u + 0.3 * w,
            2.0 * w + 0.3 * v,
        ]
    };
    let bracket = [[-3.0, 3.0]; 3];
    let (by_descent, _) = minimise(surface, [-1.0, 1.0, 2.0], bracket, 1e-10).unwrap();
    let (by_force, _) =
        minimise_by_gradient(|p| (surface(p), slope(p)), [-1.0, 1.0, 2.0], bracket, 1e-10).unwrap();
    for (axis, expected) in [(0, 1.0), (1, -2.0), (2, 0.5)] {
        assert!(
            fabs(by_descent[axis] - expected) < 1e-8,
            "coordinate {axis} by descent: {} against {expected}",
            by_descent[axis]
        );
        assert!(
            fabs(by_force[axis] - expected) < 1e-8,
            "coordinate {axis} by force: {} against {expected}",
            by_force[axis]
        );
    }
}

#[test]
fn a_curvature_of_three_coordinates_is_the_matrix_they_have() {
    // The same surface, whose Hessian is `[[2, 0.5, 0], [0.5, 2, 0.3], [0, 0.3, 2]]` everywhere. The off-diagonals
    // are the elements that exercise the symmetrisation in `N` dimensions — each is computed from both of its axes
    // and averaged — and the zero is the one that must stay zero rather than becoming a small number.
    let slope = |p: [f64; 3]| {
        let (u, v, w) = (p[0] - 1.0, p[1] + 2.0, p[2] - 0.5);
        [
            2.0 * u + 0.5 * v,
            2.0 * v + 0.5 * u + 0.3 * w,
            2.0 * w + 0.3 * v,
        ]
    };
    let matrix = curvature(
        |p| {
            let (u, v, w) = (p[0] - 1.0, p[1] + 2.0, p[2] - 0.5);
            (u * u + v * v + w * w + 0.5 * u * v + 0.3 * v * w, slope(p))
        },
        [0.4, -0.9, 1.3],
        1e-3,
    );
    let expected = [[2.0, 0.5, 0.0], [0.5, 2.0, 0.3], [0.0, 0.3, 2.0]];
    for (row, line) in expected.iter().enumerate() {
        for (column, &want) in line.iter().enumerate() {
            assert!(
                fabs(matrix[row][column] - want) < 1e-9,
                "H[{row}][{column}] = {} against {want}",
                matrix[row][column]
            );
        }
    }
    // Symmetric by construction, which is a statement about the code rather than about the surface: that is why it is
    // compared bit for bit.
    for row in 0..3 {
        for column in 0..3 {
            assert_eq!(matrix[row][column].to_bits(), matrix[column][row].to_bits());
        }
    }
}

#[test]
fn a_scan_holds_one_coordinate_of_three() {
    // The held coordinate is the third, which is the case a two-coordinate scan could not express at all.
    let surface = |p: [f64; 3]| {
        let (u, v, w) = (p[0] - 1.0, p[1] + 2.0, p[2] - 0.5);
        (u * u + v * v + w * w, [2.0 * u, 2.0 * v, 2.0 * w])
    };
    let along = [-1.0, 0.0, 1.0, 2.0];
    let mut out = [[0.0; 3]; 4];
    let relaxed = scan(
        surface,
        [0.0, 0.0, 0.0],
        [[-3.0, 3.0]; 3],
        1e-10,
        2,
        &along,
        &mut out,
    );
    assert_eq!(relaxed, along.len());
    for (point, &held) in out.iter().zip(&along) {
        assert!(
            point[2] == held,
            "the held coordinate moved to {}",
            point[2]
        );
        assert!(fabs(point[0] - 1.0) < 1e-9, "x = {}", point[0]);
        assert!(fabs(point[1] + 2.0) < 1e-9, "y = {}", point[1]);
    }
}
