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
//!
//! Elements 1 and 4 are the bit-for-bit gate: an uncontracted basis through this file must be the calculation
//! [`crate::gaussian_rhf::solve`] does, and "must be" means `to_bits`. Elements 1, 2 and 3 are the variational
//! ladder: contracting three primitives into two functions and then into one can only *raise* the energy, because
//! each basis spans a subspace of the one before it. Elements 5 and 6 gate the `sp` shell against the `s` shell it
//! shares its coefficients with, and the three `p` components against each other.

use core::fmt::Write as _;

use helicity_dmath::{fabs, is_finite};

use super::*;
use crate::basis::{basis, Basis};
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
    r#""coefficients":[["0.3000000E+00","0.7000000E+00"]]}]}}}"#,
);

/// The origin, where every case's functions sit.
const O: [f64; 3] = [0.0, 0.0, 0.0];

fn element(z: u8) -> Basis {
    basis(OWN, z).expect("the test document parses")
}

fn place(z: u8, out: &mut [Function]) -> usize {
    placement(O, &element(z), out).expect("the destination is big enough")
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
    for z in 1u8..7 {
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
