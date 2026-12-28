//! The gates the BSE reader is held to: a document of this crate's own, for the format.
//!
//! Nothing here carries a basis set. The document below is schema `0.1` in shape and this file's invention in
//! every number, because the format is what is being gated; the tables belong to MolSSI's distributor and stay
//! behind the seam, on a reading of `redistributable: false` taken on 2026-12-16.
//!
//! The same reader against the real bytes is `tests/basis_offline.rs`, which reads a directory and so lives where
//! the file system and `std` do — `ci/kernel-policy.sh` R6 keeps this file free of both.

use super::*;

/// A schema-`0.1` document in the exchange's shape, with numbers written for this test.
///
/// It carries the three cases the real files carry and a parser can get wrong: a plain contracted `s` shell, an
/// `sp` shell whose two columns share one exponent set, and a single-primitive column with a unit coefficient —
/// the no-op contraction 6-31G's hydrogen valence function really is.
const OWN: &str = r#"{
    "molssi_bse_schema": {
        "schema_type": "complete",
        "schema_version": "0.1"
    },
    "revision_description": "written for this test",
    "revision_date": "2026-12-16",
    "elements": {
        "1": {
            "electron_shells": [
                {
                    "function_type": "gto",
                    "region": "valence",
                    "angular_momentum": [
                        0
                    ],
                    "exponents": [
                        "0.2500000E+01",
                        "0.5000000E+00"
                    ],
                    "coefficients": [
                        [
                            "0.1543290E+00",
                            "0.5353281E+00"
                        ]
                    ]
                }
            ],
            "references": []
        },
        "8": {
            "electron_shells": [
                {
                    "function_type": "gto",
                    "angular_momentum": [
                        0
                    ],
                    "exponents": [
                        "0.3000000E+01"
                    ],
                    "coefficients": [
                        [
                            "0.1000000E+01"
                        ]
                    ]
                },
                {
                    "function_type": "gto",
                    "angular_momentum": [
                        0,
                        1
                    ],
                    "exponents": [
                        "0.2000000E+01",
                        "0.4000000E+00"
                    ],
                    "coefficients": [
                        [
                            "-0.1000000E+00",
                            "0.7000000E+00"
                        ],
                        [
                            "0.1559163E+00",
                            "0.6076837E+00"
                        ]
                    ]
                }
            ],
            "references": []
        }
    },
    "name": "OWN"
}"#;

/// A document carrying what [`OWN`] does not: a `d` shell of its own, and an `spd` shell whose three columns
/// share one exponent set. The numbers are this file's invention for the same reason [`OWN`]'s are.
const WITH_D: &str = r#"{
    "molssi_bse_schema": {
        "schema_type": "complete",
        "schema_version": "0.1"
    },
    "elements": {
        "8": {
            "electron_shells": [
                {
                    "function_type": "gto",
                    "angular_momentum": [
                        2
                    ],
                    "exponents": [
                        "0.1500000E+01",
                        "0.3000000E+00"
                    ],
                    "coefficients": [
                        [
                            "0.4000000E+00",
                            "0.7000000E+00"
                        ]
                    ]
                },
                {
                    "function_type": "gto",
                    "angular_momentum": [
                        0,
                        1,
                        2
                    ],
                    "exponents": [
                        "0.9000000E+00"
                    ],
                    "coefficients": [
                        [
                            "0.1000000E+01"
                        ],
                        [
                            "0.1000000E+01"
                        ],
                        [
                            "0.1000000E+01"
                        ]
                    ]
                }
            ]
        }
    }
}"#;

#[test]
fn a_d_shell_spans_six_cartesian_functions_and_an_spd_shell_spans_ten() {
    let oxygen = basis_cartesian(WITH_D, 8).expect("oxygen is in the document");
    let d = &oxygen.shells()[0];
    assert_eq!(d.angular(0), 2);
    // Six, not five: the Cartesian quadratics, contamination included. See `gaussian::components`.
    assert_eq!(d.cartesians(0), 6);
    assert_eq!(d.columns(), 1);

    let spd = &oxygen.shells()[1];
    assert_eq!(spd.columns(), 3, "an spd shell is three columns");
    assert_eq!(spd.cartesians(0), 1);
    assert_eq!(spd.cartesians(1), 3);
    assert_eq!(spd.cartesians(2), 6);
    // One column of six, then a column each of one, three and six: the count a basis *name* promises.
    assert_eq!(oxygen.functions(), 6 + 1 + 3 + 6);
}

#[test]
fn a_d_column_is_refused_until_the_caller_says_which_d_it_is() {
    // The one fact the format is silent about. Schema `0.1`'s `electron_shell` has five members and none of them
    // distinguishes six Cartesian functions from five pure ones, so the same bytes are two different basis sets and
    // both parse. `basis` therefore refuses the column rather than choosing, and `basis_cartesian` is the claim.
    assert_eq!(basis(WITH_D, 8).err(), Some(BasisError::Harmonic(0)));
    // The second shell is the `spd` one, whose `d` column is the third — the index the error carries is the column,
    // not the shell, because that is the thing whose meaning is unstated.
    let spd_only = WITH_D.replacen(
        "\"angular_momentum\": [\n                        2\n                    ]",
        "\"angular_momentum\": [\n                        0\n                    ]",
        1,
    );
    assert_ne!(spd_only, WITH_D, "the case did not change the document");
    assert_eq!(basis(&spd_only, 8).err(), Some(BasisError::Harmonic(2)));
    // And the claim buys all sixteen functions, including the six the refused read would have produced.
    let claimed = basis_cartesian(WITH_D, 8).expect("the convention is stated");
    assert_eq!(claimed.functions(), 16);
    assert_eq!(claimed.shells()[0].cartesians(0), 6);
}

#[test]
fn an_s_and_p_document_is_read_by_either_reader_and_identically() {
    // The refusal is *only* about `d`: a document with no `d` column must not care which reader it went through,
    // or the fix for a silent substitution would have changed every basis that was never ambiguous.
    for z in [1u8, 8] {
        let plain = basis(OWN, z).expect("s and p only");
        let claimed = basis_cartesian(OWN, z).expect("the same document, stated");
        assert_eq!(plain, claimed, "Z={z}");
        assert_eq!(plain.functions(), claimed.functions());
    }
}

#[test]
fn an_f_rides_the_d_claim_and_a_g_is_refused() {
    // `f` carries the same unstated fact as `d` — ten Cartesian cubics or seven pure harmonics — so it rides the
    // same claim; `g` and above remain over capacity however the caller claims, and are refused by the claimed
    // reader too.
    let with_f = WITH_D.replacen(
        "\"angular_momentum\": [\n                        2\n                    ]",
        "\"angular_momentum\": [\n                        3\n                    ]",
        1,
    );
    assert_eq!(basis(&with_f, 8).err(), Some(BasisError::Harmonic(0)));
    let claimed = basis_cartesian(&with_f, 8).expect("the convention is stated");
    assert_eq!(claimed.functions(), 20);
    assert_eq!(claimed.shells()[0].cartesians(0), 10);
    let with_g = WITH_D.replacen(
        "\"angular_momentum\": [\n                        2\n                    ]",
        "\"angular_momentum\": [\n                        4\n                    ]",
        1,
    );
    assert_eq!(
        basis_cartesian(&with_g, 8).err(),
        Some(BasisError::Angular(4))
    );
}

#[test]
fn a_shell_arrives_with_its_exponents_and_one_column_per_angular_momentum() {
    let hydrogen = basis(OWN, 1).expect("hydrogen is in the document");
    assert_eq!(hydrogen.shells().len(), 1);
    let shell = &hydrogen.shells()[0];
    assert_eq!(shell.primitives(), 2);
    assert_eq!(shell.columns(), 1);
    assert_eq!(shell.angular(0), 0);
    assert_eq!(shell.exponent(0), 2.5);
    assert_eq!(shell.exponent(1), 0.5);
    assert_eq!(shell.coefficient(0, 0), 0.1543290);
    // One s function, and it is a contraction rather than a primitive.
    assert_eq!(hydrogen.functions(), 1);
    assert!(!shell.is_uncontracted(0));

    // Oxygen: a single-primitive `s` shell and an `sp` shell that shares one exponent set between two columns.
    let oxygen = basis(OWN, 8).expect("oxygen is in the document");
    assert_eq!(oxygen.shells().len(), 2);
    let first = &oxygen.shells()[0];
    assert_eq!(first.primitives(), 1);
    assert!(
        first.is_uncontracted(0),
        "a single primitive with a unit coefficient"
    );
    let sp = &oxygen.shells()[1];
    assert_eq!(sp.columns(), 2);
    assert_eq!(sp.angular(0), 0);
    assert_eq!(sp.angular(1), 1);
    assert_eq!(sp.cartesians(0), 1);
    assert_eq!(sp.cartesians(1), 3);
    // One s, one s and three p: five functions, which is what the *name* of a minimal basis promises and what no
    // table of exponents can be checked against on its own.
    assert_eq!(oxygen.functions(), 5);
    assert_eq!(oxygen.widest(), 2);
}

#[test]
fn the_three_number_shapes_the_exchange_writes_are_all_numbers() {
    // An exponent with a sign and a power of ten, the way every exponent is written.
    assert_eq!(parse_number("0.2500000E+01", 0), Ok(2.5));
    assert_eq!(parse_number("-0.9996723E-01", 0), Ok(-0.09996723));
    // A coefficient with no exponent at all — 6-31G's hydrogen valence function is written this way.
    assert_eq!(parse_number("1.0000000", 0), Ok(1.0));
    assert_eq!(parse_number("0", 0), Ok(0.0));
    assert_eq!(parse_number("+3", 0), Ok(3.0));
    assert_eq!(parse_number("12", 0), Ok(12.0));
    // A malformed mantissa is not read as far as it goes.
    for text in ["", "-", ".", "1.0.0", "0x10", "1 ", " 1", "one", "1,0"] {
        assert_eq!(
            parse_number(text, 0),
            Err(BasisError::NotANumber(0)),
            "{text:?} was read as a number"
        );
    }
    // A missing exponent is specifically an exponent refusal, not a generic mantissa failure.
    for text in ["1e", "1e+", "1E"] {
        assert_eq!(
            parse_number(text, 0),
            Err(BasisError::BadNumberExponent(0)),
            "{text:?} was not named as an exponent refusal"
        );
    }
}

#[test]
fn long_exponents_are_refused_without_wrapping_or_saturating() {
    for text in [
        "1.0e99999999999",
        "1.0e-99999999999",
        "1.0e-2147483648",
        "1.0e400",
        "1.0e-400",
        "1.0e401",
    ] {
        assert_eq!(
            parse_number(text, 0),
            Err(BasisError::BadNumberExponent(0)),
            "{text:?} must be refused"
        );
    }
    // The public reader carries the same named refusal, rather than collapsing it to `None` or `NotANumber`.
    let broken = OWN.replacen("\"0.2500000E+01\"", "\"1.0e99999999999\"", 1);
    assert!(matches!(
        basis(&broken, 1),
        Err(BasisError::BadNumberExponent(_))
    ));
}

#[test]
fn a_huge_mantissa_is_refused_as_a_mantissa() {
    let huge = "9".repeat(400);
    assert_eq!(
        parse_number(&huge, 0),
        Err(BasisError::NotANumber(0)),
        "an infinite mantissa is not a coefficient"
    );
}

#[test]
fn the_unit_mantissa_boundary_is_explicit() {
    // For `1.0`, 308 is the largest positive exponent that still produces a finite value. Repeated
    // multiplication by ten has a deterministic rounding error here, so the expected value is the exact
    // result of that algorithm, not a clamped `1e308` literal.
    assert_eq!(parse_number("1.0e308", 0), Ok(9.999999999999998e307));
    assert_eq!(
        parse_number("1.0e309", 0),
        Err(BasisError::BadNumberExponent(0))
    );

    // For the same mantissa, -323 is the largest negative exponent that remains nonzero. -324 underflows.
    assert_eq!(parse_number("1.0e-323", 0), Ok(1e-323));
    assert_eq!(
        parse_number("1.0e-324", 0),
        Err(BasisError::BadNumberExponent(0))
    );
}

#[test]
fn an_unknown_member_does_not_stop_the_reader() {
    // A schema revision that adds a field must not be a parse error, or every dataset ages into a refusal. The
    // member is stepped over structurally rather than skipped by a search for the next brace.
    let extended = OWN
        .replace(
            "\"name\": \"OWN\"",
            "\"name\": \"OWN\", \"tags\": [\"test\"], \"auxiliaries\": {\"jkfit\": {\"nested\": [1, 2, {}]}}",
        )
        .replace(
            "\"function_type\": \"gto\",",
            "\"function_type\": \"gto\", \"extra\": [true, false, null],",
        );
    let oxygen = basis(&extended, 8).expect("the added members are not this reader's business");
    assert_eq!(oxygen.functions(), 5);
}

/// The two-exponent `sp` shell of [`OWN`], indented as the document writes it.
const SP_EXPONENTS: &str = concat!(
    "\"exponents\": [\n",
    "                        \"0.2000000E+01\",\n",
    "                        \"0.4000000E+00\"\n",
    "                    ]"
);

/// The same shell with one exponent, so the columns no longer have a length to match.
const SHORT_EXPONENTS: &str = concat!(
    "\"exponents\": [\n",
    "                        \"0.2000000E+01\"\n",
    "                    ]"
);

/// Four columns where [`OWN`] has two: one more than [`MAX_COLUMNS`].
///
/// All four are `s`, so the refusal being gated is the width alone — a `d` here would race the convention check and
/// the case would pass for the wrong reason.
///
/// The leading quote is missing on purpose: the case table's `from` strings start at `angular_momentum` too, so the
/// member's opening quote stays in the document where it belongs.
const FOUR_COLUMNS_ANGULAR: &str = concat!(
    "angular_momentum\": [\n",
    "                        0,\n",
    "                        0,\n",
    "                        0,\n",
    "                        0\n",
    "                    ]",
);

/// Nine exponents where [`OWN`] has one, which is one more than [`MAX_PRIMITIVES`].
const NINE_EXPONENTS: &str = concat!(
    "\"0.2500000E+01\",\"0.2500000E+01\",\"0.2500000E+01\",",
    "\"0.2500000E+01\",\"0.2500000E+01\",\"0.2500000E+01\",",
    "\"0.2500000E+01\",\"0.2500000E+01\",\"0.2500000E+01\",",
);

#[test]
fn every_refusal_names_what_it_refused() {
    // (from, to, which element the broken shell is in, what is refused). The element matters: a document with a
    // broken hydrogen and a sound oxygen still has a sound oxygen, and a test that parsed the wrong one would call
    // the reader correct for reading the half it left alone.
    let cases: [(&str, &str, u8, BasisError); 9] = [
        (
            "\"function_type\": \"gto\"",
            "\"function_type\": \"ecp\"",
            1,
            BasisError::NotGto,
        ),
        (
            "angular_momentum\": [\n                        0,\n                        1\n                    ]",
            "angular_momentum\": [\n                        0,\n                        3\n                    ]",
            8,
            // `f` rides the `d` convention claim, so the unclaimed reader refuses the column as harmonic —
            // the index carried is the column's, here the second.
            BasisError::Harmonic(1),
        ),
        (
            "angular_momentum\": [\n                        0,\n                        1\n                    ]",
            FOUR_COLUMNS_ANGULAR,
            8,
            // Four columns is one more than a shell may hold, `spd` being the widest there is.
            BasisError::TooManyColumns(4),
        ),
        (
            SP_EXPONENTS,
            SHORT_EXPONENTS,
            8,
            BasisError::RaggedColumn {
                exponents: 1,
                coefficients: 2,
            },
        ),
        (
            "\"0.1559163E+00\",\n                            \"0.6076837E+00\"",
            "\"0.1559163E+00\"",
            8,
            BasisError::RaggedColumn {
                exponents: 2,
                coefficients: 1,
            },
        ),
        (
            "\"schema_version\": \"0.1\"",
            "\"schema_version\": \"1.0\"",
            8,
            BasisError::Schema(1),
        ),
        (
            "\"0.2500000E+01\",",
            NINE_EXPONENTS,
            1,
            BasisError::TooManyPrimitives(9),
        ),
        (
            "\"exponents\": [\n                        \"0.3000000E+01\"\n                    ]",
            "\"exponents\": [\n                        \"-0.3000000E+01\"\n                    ]",
            8,
            // A negative exponent is not a Gaussian width; the shell is refused where it stands.
            BasisError::BadExponent(0),
        ),
        (
            "\"exponents\": [\n                        \"0.3000000E+01\"\n                    ]",
            "\"exponents\": [\n                        \"0.3000x00E+01\"\n                    ]",
            8,
            BasisError::NotANumber(0),
        ),
    ];
    for (from, to, z, want) in cases {
        let broken = OWN.replacen(from, to, 1);
        assert_ne!(broken, OWN, "the case did not change the document: {from}");
        let got = basis(&broken, z).err();
        // The offsets in `NotANumber` are positions in the document, not part of what is being checked here.
        let matched = match (&got, &want) {
            (Some(BasisError::NotANumber(_)), BasisError::NotANumber(_)) => true,
            (got, want) => got == &Some(*want),
        };
        assert!(matched, "{from} gave {got:?}, wanted {want:?}");
    }
    // An element that is not in the file, and a document that is not JSON at all.
    assert_eq!(basis(OWN, 6).err(), Some(BasisError::NoElement(6)));
    assert_eq!(
        basis("{\"elements\": {}}", 8).err(),
        Some(BasisError::NoElement(8))
    );
    assert_eq!(
        basis("{\"elements\": {\"8\": {\"electron_shells\": []}}}", 8).err(),
        Some(BasisError::NoShells)
    );
    assert!(matches!(
        basis("{\"elements\" 8}", 8).err(),
        Some(BasisError::Syntax(_))
    ));
    // An escaped string is refused rather than half-read: this reader does not implement unescaping, and pretending
    // to would be the one place it claimed a JSON it does not parse.
    assert!(matches!(
        basis("{\"name\": \"a\\\"b\"}", 8).err(),
        Some(BasisError::Syntax(_))
    ));
}

/// A source built for the test. The name and revision are this file's invention, and the bytes are the document
/// above: a test may not write a GATED record's id into a string literal, because `tools/check-classes.mjs` R2
/// greps the kernel for it and is right to — the rule is that gated *data* does not compile in, and the cheapest
/// way to keep that rule checkable is to keep the name out too.
struct Stand {
    redistributable: bool,
}

impl crate::nuclear::Licenced for Stand {
    fn redistributable(&self) -> bool {
        self.redistributable
    }
}

impl BasisSource for Stand {
    fn dataset(&self) -> &'static str {
        "invented-for-the-test"
    }
    fn revision(&self) -> &'static str {
        "revision-zero"
    }
    fn text(&self) -> &str {
        OWN
    }
}

#[test]
fn a_source_carries_its_table_into_the_functions() {
    // The seam's whole job: the element and the table arrive together, so a geometry computed from this basis
    // carries the dataset that produced it instead of a bare number.
    let honest = Stand {
        redistributable: true,
    };
    let element = read(&honest, 8).expect("the test document parses");
    assert_eq!(element.basis, basis(OWN, 8).expect("the same read"));
    assert_eq!(element.prov.dataset, "invented-for-the-test");
    assert_eq!(element.prov.revision, "revision-zero");
    // The element it carries is the one the contraction layer takes.
    let mut room = [crate::contraction::Function::new(
        &[crate::gaussian::Primitive::s([0.0; 3], 1.0)],
        &[1.0],
    ); 16];
    let count = crate::contraction::placement([0.0; 3], &element.basis, &mut room)
        .expect("sixteen functions is room for an element");
    assert_eq!(count, element.basis.functions());
}

#[test]
fn a_release_build_refuses_a_table_that_may_not_be_redistributed() {
    // The seam decides *whether* a source may be used, never *what* it says: the read is identical, which is why
    // the two are separate and why both branches of `admits` are exercised here rather than compiled away.
    let gated = Stand {
        redistributable: false,
    };
    assert_eq!(
        read(&gated, 8).expect("still parses").basis,
        basis(OWN, 8).expect("the same read")
    );
    assert!(!crate::nuclear::admits(
        crate::nuclear::BuildProfile::Release,
        &gated
    ));
    assert!(crate::nuclear::admits(
        crate::nuclear::BuildProfile::Development,
        &gated
    ));
}

#[test]
fn a_source_that_does_not_parse_is_refused_by_the_reader() {
    // A source is not a promise that the bytes are good. The reader's own refusal comes through unchanged,
    // because a seam that turned a broken file into an empty basis would be worse than no seam.
    struct Broken;
    impl crate::nuclear::Licenced for Broken {
        fn redistributable(&self) -> bool {
            true
        }
    }
    impl BasisSource for Broken {
        fn dataset(&self) -> &'static str {
            "invented-for-the-test"
        }
        fn revision(&self) -> &'static str {
            "revision-zero"
        }
        fn text(&self) -> &str {
            "{\"elements\": {}}"
        }
    }
    assert_eq!(read(&Broken, 8).err(), Some(BasisError::NoElement(8)));
}
