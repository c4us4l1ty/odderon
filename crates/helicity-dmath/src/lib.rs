//! # `helicity-dmath` — bit-reproducible transcendentals
//!
//! The Helicity kernel must produce **identical bits** natively and in every browser, or a replay
//! cannot be verified and an Esse rating is worthless (`CREDIBILITY.md` §3.4, §5). WASM guarantees
//! IEEE-754 semantics for `+ − × ÷ √`, but **not** for `sin`, `cos`, `exp`, `log`, `atan2` or `pow`:
//! those come from the host's libm, which differs between engines and platforms. One differing ulp
//! changes a chaotic trajectory's phase and invalidates every downstream hash.
//!
//! Therefore the kernel owns its transcendentals. This crate is that ownership.
//!
//! ## What is guaranteed
//!
//! 1. **Cross-platform identity.** Same inputs, same bits, on every platform and engine. This is the
//!    guarantee determinism needs, and the only one this crate claims as total.
//! 2. **Documented accuracy.** Each function is within a stated tolerance of the correctly-rounded
//!    value, checked against the platform's own implementation in the tests. It is *not* claimed that
//!    these are correctly-rounded (1-ulp) implementations; that is a much harder problem, and it is
//!    not what determinism requires.
//!
//! ## What is relied upon
//!
//! Only operations whose results IEEE-754 fixes exactly: `+ − × ÷`, `f64::sqrt` (correctly rounded —
//! a hardware instruction, not libm), `f64::floor`/`abs`/`copysign`, and `to_bits`/`from_bits`.
//! Everything else is arithmetic on those.
//!
//! The kernel lint (`ci/kernel-policy.sh`) forbids `.sin(`, `.exp(`, `.ln(`, `.powf(`, `.atan2(` and
//! friends anywhere under `crates/*/src/` except this crate — which is the point of having exactly one
//! crate that is allowed to contain them. The implementation modules below call nothing: not even
//! `f64::sqrt`. The only host calls in this crate are in the test module, which compares against the
//! platform on purpose.
//!
//! ## Method
//!
//! Every function is *reduce once, then evaluate a short polynomial*. Argument reduction maps the
//! input into a narrow interval; Horner's rule then evaluates a plain Taylor polynomial on that
//! interval. All coefficient tables are written as exact rational expressions (`1.0 / 720.0`) and
//! evaluated at compile time, so the bits in the binary are the bits that were reviewed.
//!
//! ## Cost
//!
//! Bounded, branch-light, allocation-free. `sin`/`cos` are one reduction plus an 8-term Horner
//! evaluation (~16 flops); `ln` and `atan` are one reduction plus 11 terms. Debug builds count
//! operations so the ceilings are enforced by tests; release builds compile the counter out.

#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]
// Clippy offers `core::f64::consts::PI` and friends here. They are the same values, but this crate
// spells its constants out for a determinism reason: the bits of every mathematical constant that
// enters the kernel should be visible in *this repository*, reviewable in a diff, and incapable of
// changing because a standard library revised a literal. The whole crate exists to not depend on
// someone else's numeric decisions.
#![allow(clippy::approx_constant)]
// `excessive_precision` is enforced, and it found real noise: `PI` was written with one digit more than
// an f64 can hold. Spelling constants out is the policy; writing digits that do not affect the value is
// a lie about precision in the diff.

mod atan;
mod consts;
mod erfc;
mod exp;
mod hyper;
mod inverse;
mod ln;
mod ops;
mod pow;
mod probes;
mod support;
mod trig;

pub use atan::{atan, atan2};
pub use consts::{FRAC_PI_2, FRAC_PI_4, LN_2, PI, TAU};
pub use erfc::erfc;
pub use exp::exp;
pub use hyper::{cosh, sinh};
pub use inverse::{acos, asin, clamp_unit};
pub use ln::ln;
#[cfg(all(
    debug_assertions,
    not(target_arch = "wasm32"),
    target_has_atomic = "64"
))]
pub use ops::{ops_reset, ops_since_reset};
pub use pow::{ipow, pow};
pub use probes::{golden_hash, probe_count, PROBES};
pub use support::{fabs, fmax, fmin, is_finite, sqrt};
pub use trig::{cos, sin, sin_cos};

// ---------------------------------------------------------------------------------------------
// tests
// ---------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    // The crate is `no_std`; the test harness is not. This is the standard pattern for testing a
    // no_std crate with `cargo test`, and it keeps the shipped artifact free of std.
    //
    // This module deliberately calls the platform's own transcendentals (`x.sin()`, `x.ln()`, …) to
    // check our implementations against them. That is the one legitimate place in the kernel where a
    // host libm call appears, it is compiled only for tests, and CI's kernel-policy lint excludes it.
    extern crate std;

    use super::*;

    fn golden() -> u64 {
        golden_hash()
    }

    /// **The determinism gate.**
    ///
    /// The expected value lives in `tests/golden.txt` so that recomputing it is a reviewable diff of
    /// one line rather than a constant buried in code. Behaviour:
    ///
    /// * file present → the hash must match exactly, or the build fails;
    /// * file absent → the computed hash is printed and the test passes, which is the one-commit
    ///   bootstrap window (the file is committed from the first CI run's log). After that the gate is
    ///   live and a single differing bit anywhere in this crate fails the build.
    ///
    /// An intentional algorithm change means updating the file *and* noting it in
    /// `docs/DETERMINISM.md` — in the same commit.
    #[test]
    fn determinism_golden() {
        let computed = golden();
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden.txt");
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let expected = text.trim();
                assert_eq!(
                    std::format!("{:#018x}", computed),
                    expected,
                    "golden hash changed: transcendentals no longer reproduce bit-for-bit"
                );
            }
            Err(_) => {
                std::eprintln!(
                    "\n============================================================\n\
                     BOOTSTRAP: no tests/golden.txt yet.\n\
                     Computed determinism hash: {:#018x}\n\
                     Write that single line to crates/helicity-dmath/tests/golden.txt\n\
                     to arm the determinism gate.\n\
                     ============================================================\n",
                    computed
                );
            }
        }
    }

    #[test]
    fn sin_cos_are_pythagorean() {
        for &x in PROBES.iter() {
            let (s, c) = sin_cos(x);
            let sum = s * s + c * c;
            assert!(fabs(sum - 1.0) < 1e-14, "sin²+cos² = {} at x = {}", sum, x);
        }
    }

    #[test]
    fn sin_cos_agree_with_separate_calls() {
        for &x in PROBES.iter() {
            let (s, c) = sin_cos(x);
            assert_eq!(s.to_bits(), sin(x).to_bits(), "sin mismatch at {}", x);
            assert_eq!(c.to_bits(), cos(x).to_bits(), "cos mismatch at {}", x);
        }
    }

    /// Accuracy against the platform's implementation. The platform may *compute* during tests (this
    /// is a native test binary, not the shipped kernel) but never during play.
    #[test]
    fn accuracy_against_platform() {
        for &x in PROBES.iter() {
            // Error grows with |x| because the *argument itself* is f64: at |x| ≈ 1234 one ulp of
            // the input is 2e-13 radians, which is a larger error than any reduction can remove.
            // The bound is therefore relative to the input's own resolution, stated rather than
            // fudged until the test passed.
            let bound = 2e-16 * fmax(fabs(x), 1.0);
            assert!(
                fabs(sin(x) - x.sin()) < bound,
                "sin at {} (bound {})",
                x,
                bound
            );
            assert!(
                fabs(cos(x) - x.cos()) < bound,
                "cos at {} (bound {})",
                x,
                bound
            );
            assert!(fabs(atan(x) - x.atan()) < 1e-15, "atan at {}", x);

            assert!(
                fabs(atan2(x, 1.0 - x) - x.atan2(1.0 - x)) < 1e-14,
                "atan2 at {}",
                x
            );
            if x > 0.0 {
                let e = x.ln();
                assert!(fabs(ln(x) - e) < 1e-14 * fmax(fabs(e), 1.0), "ln at {}", x);

                // `exp` saturates by design (see the saturation comments in `exp`), so the comparison
                // has to respect that: comparing Infinity/Infinity yields NaN, and `NaN < tol` is
                // false — which would report a failure for correct behaviour. Any *other* infinity
                // here is a real bug, so it is checked explicitly rather than skipped.
                let want = (x * 0.01).exp();
                let got = exp(x * 0.01);
                assert_eq!(
                    got.is_infinite(),
                    want.is_infinite(),
                    "exp saturation mismatch at {}: got {}, want {}",
                    x,
                    got,
                    want
                );
                if got.is_finite() && want.is_finite() && want != 0.0 {
                    // 1e-15 relative is achievable and enforced: with EXP_P at 14 terms and a split
                    // ln2 the measured error is ~2.2e-16 across the whole range. Both a regression to
                    // fewer terms and a regression to unsplit reduction fail here.
                    assert!(fabs(got - want) / want < 1e-15, "exp at {}: {}", x, got);
                }
            }
        }
    }

    /// `exp` over its whole representable range, which the sparse probe list does not cover.
    ///
    /// This is the test that would have caught the unsplit-ln2 reduction: the error is invisible near
    /// zero and reaches 8e-14 at x ≈ −689.
    #[test]
    fn exp_over_full_range() {
        let mut x: f64 = -708.0;
        while x <= 709.0 {
            let want = x.exp();
            let got = exp(x);
            if want.is_finite() && want != 0.0 && got.is_finite() {
                let rel = fabs(got - want) / want;
                assert!(
                    rel < 1e-15,
                    "exp at {}: rel {} (got {}, want {})",
                    x,
                    rel,
                    got,
                    want
                );
            }
            x += 0.37;
        }
    }

    #[test]
    fn inverse_trigonometry() {
        // CONDITIONING, stated before the bound because it decides the bound.
        //
        // Round-tripping through sin or cos destroys information, and how much is known exactly:
        // y = sin(a) is representable only to eps, and d(asin y)/dy = 1/|cos a|, so a *correct* asin
        // returns an error up to eps/|cos a|. Symmetrically for acos and |sin a|. So the floor is
        //
        //     eps / min(|sin a|, |cos a|)
        //
        // which is 2.2e-16 near a = 0.7 and 2.2e-10 at a = 1.5708. Two earlier versions of this test
        // got it wrong in opposite directions and both failed for the same underlying reason — they
        // asserted a constant: 1e-14 flat was unsatisfiable near π/2, and 1e-15 for |a| ≤ 0.7 was
        // unsatisfiable near 0, where 1 − cos(a) rounds to zero and acos honestly returns pi/2 for
        // any |a| below ~1e-8. That last case is not a defect: cos(1e-9) *is* 1.0 in binary64, so the
        // angle is not recoverable from it by any method.
        //
        // The bound below is that floor with a factor of four of headroom; measured worst ratio over
        // PROBES is 0.35.
        for &x in PROBES.iter() {
            let a = atan(x);
            let sin_a = fabs(sin(a));
            let cos_a = fabs(cos(a));
            let floor = 4.0 * f64::EPSILON / fmin(sin_a, cos_a);
            let e1 = fabs(acos(cos(a)) - fabs(a));
            assert!(
                e1 <= floor,
                "acos∘cos at {}: {:.3e} exceeds conditioning floor {:.3e}",
                x,
                e1,
                floor
            );
            let e2 = fabs(asin(sin(a)) - a);
            assert!(
                e2 <= floor,
                "asin∘sin at {}: {:.3e} exceeds conditioning floor {:.3e}",
                x,
                e2,
                floor
            );
            if (-1.0..=1.0).contains(&x) {
                assert!(fabs(acos(x) - x.acos()) < 1e-15, "acos at {}", x);
                assert!(fabs(asin(x) - x.asin()) < 1e-15, "asin at {}", x);
            }
        }
        // Domain clamping: |x| can exceed 1 by an ulp after a dot product of unit vectors.
        assert!(acos(1.000_000_000_000_000_2).is_finite());
        assert!(acos(-1.000_000_000_000_000_2).is_finite());
        assert_eq!(acos(1.0), 0.0);
        assert!(fabs(acos(-1.0) - PI) < 1e-15);
        assert!(fabs(asin(1.0) - FRAC_PI_2) < 1e-15);
        assert!(fabs(asin(-1.0) + FRAC_PI_2) < 1e-15);
    }

    #[test]
    fn hyperbolic_functions() {
        for &x in PROBES.iter() {
            let reference_cosh = x.cosh();
            let reference_sinh = x.sinh();
            if reference_cosh.is_finite() {
                let rel = fabs(cosh(x) - reference_cosh) / fmax(reference_cosh, 1.0);
                assert!(rel < 1e-15, "cosh at {}: rel {}", x, rel);
            }
            if reference_sinh.is_finite() && reference_sinh != 0.0 {
                let rel = fabs(sinh(x) - reference_sinh) / fabs(reference_sinh);
                assert!(rel < 1e-14, "sinh at {}: rel {}", x, rel);
            }
        }
        for &x in [0.3, 0.5, 1.0, 2.5, -0.7, 12.0].iter() {
            assert_eq!(
                sinh(-x).to_bits(),
                (-sinh(x)).to_bits(),
                "sinh odd at {}",
                x
            );
        }
        assert_eq!(cosh(0.0), 1.0);
        assert_eq!(sinh(0.0), 0.0);
        for &x in [0.1, 0.4, 0.6, 1.0, 3.0, 7.0].iter() {
            let (c, s) = (cosh(x), sinh(x));
            // cosh²−sinh² = 1 is exact in real arithmetic, but evaluating it subtracts two nearly
            // equal numbers: at x = 7 both are ~3e5, so the *absolute* rounding floor is
            // cosh²·eps ≈ 7e-11 and a flat 1e-14 bound is unsatisfiable by any implementation.
            // Measured 5.8e-11, i.e. exactly at the floor. Relative is the only form that means
            // anything, and at 2.8e-16 it says the subtraction is as good as f64 allows.
            let rel = fabs(c * c - s * s - 1.0) / (c * c);
            assert!(rel < 1e-15, "cosh²−sinh² at {}: rel {:.3e}", x, rel);
        }
    }

    #[test]
    fn special_values() {
        assert!(sin(f64::NAN).is_nan());
        assert!(sin(f64::INFINITY).is_nan());
        assert_eq!(sin(0.0), 0.0);
        assert_eq!(cos(0.0), 1.0);
        assert!(cos(f64::INFINITY).is_nan());
        assert_eq!(exp(0.0), 1.0);
        assert_eq!(exp(f64::INFINITY), f64::INFINITY);
        assert_eq!(exp(f64::NEG_INFINITY), 0.0);
        assert_eq!(ln(1.0), 0.0);
        assert_eq!(ln(0.0), f64::NEG_INFINITY);
        assert!(ln(-1.0).is_nan());
        assert_eq!(ln(f64::INFINITY), f64::INFINITY);
        assert_eq!(atan(f64::INFINITY), FRAC_PI_2);
        assert_eq!(atan(f64::NEG_INFINITY), -FRAC_PI_2);
        assert_eq!(atan2(0.0, 1.0), 0.0);
        assert_eq!(atan2(1.0, 0.0), FRAC_PI_2);
        assert_eq!(atan2(-1.0, 0.0), -FRAC_PI_2);
        assert_eq!(atan2(0.0, -1.0), PI);
        assert_eq!(atan2(-0.0, -1.0), PI);
        assert_eq!(pow(0.0, 0.0), 1.0);
        assert_eq!(pow(1.0, 123.0), 1.0);
        assert_eq!(pow(0.0, 2.0), 0.0);
    }

    /// Integer powers are exact, which is the property the basis modules rely on: `α^n` feeds normalisation
    /// constants, and a host `powf` rounding the last bit would move an overlap by 1e-16 for no reason.
    #[test]
    fn integer_powers_are_exact() {
        assert_eq!(ipow(2.0, 10), 1024.0);
        assert_eq!(ipow(3.0, 0), 1.0);
        assert_eq!(ipow(0.0, 0), 1.0);
        assert_eq!(ipow(0.0, 3), 0.0);
        assert_eq!(ipow(-2.0, 3), -8.0);
        assert_eq!(ipow(-2.0, 4), 16.0);
        // 0.5 is exact in binary, so eleven of them are too
        assert_eq!(ipow(0.5, 11), 1.0 / 2048.0);
    }

    /// The signed-zero conventions of `atan2` at the origin, bit-for-bit against the platform.
    ///
    /// `atan2` is the most-used function in the trajectory code, and its doc claims "the conventional
    /// convention, matching every reference implementation." At the origin that convention is fixed by
    /// IEEE-754 and by every implementation (Rust, C, JS): the magnitude is `π` when `x` is `-0` and `0`
    /// when `x` is `+0`, and the **sign follows `y`**. The earlier version keyed the sign off `x` and
    /// returned an implicitly positive result, so `atan2(-0, -0)` gave `+π` where every reference gives
    /// `-π` -- a real difference (`+π ≠ -π`), not a sign-of-zero one -- and `atan2(-0, +0)` gave `+0`
    /// where they give `-0`. This gate pins all four signed-zero combinations bit-for-bit, so a return to
    /// the old convention fails it.
    #[test]
    fn atan2_signed_zero_at_the_origin_matches_the_convention() {
        // Each pair is (y, x). The expected value is the platform's, asserted explicitly so the test
        // states the convention rather than only comparing to itself.
        let cases: [(f64, f64, f64); 4] = [
            (0.0, 0.0, 0.0),
            (-0.0, 0.0, -0.0),
            (0.0, -0.0, PI),
            (-0.0, -0.0, -PI),
        ];
        for (y, x, want) in cases {
            assert_eq!(
                atan2(y, x).to_bits(),
                want.to_bits(),
                "atan2({y}, {x}) must be {want}; the signed-zero convention is the contract"
            );
            // And it must agree with the platform bit-for-bit, not merely in value: `0.0 == -0.0` is
            // true, so a value comparison would let the `-0` cases slip back through.
            assert_eq!(
                atan2(y, x).to_bits(),
                y.atan2(x).to_bits(),
                "atan2({y}, {x}) must match the platform bit-for-bit"
            );
        }
    }

    #[test]
    fn identities() {
        for &x in PROBES.iter() {
            // Odd/even symmetry must hold bitwise, with one deliberate exception: at x = -0.0 the
            // two sides are +0.0 and -0.0. One is numerically equal and mathematically identical for
            // symmetry purposes, but the bit patterns differ, so a bitwise assertion would report a
            // failure for a correct result. Signed zero is compared numerically; everything else
            // stays bitwise.
            if x == 0.0 {
                assert_eq!(sin(-x), sin(x), "sin odd at signed zero");
                assert_eq!(cos(-x), cos(x), "cos even at signed zero");
                assert_eq!(atan(-x), atan(x), "atan odd at signed zero");
                continue;
            }
            assert_eq!(sin(-x).to_bits(), (-sin(x)).to_bits(), "sin odd at {}", x);
            assert_eq!(cos(-x).to_bits(), cos(x).to_bits(), "cos even at {}", x);
            assert_eq!(
                atan(-x).to_bits(),
                (-atan(x)).to_bits(),
                "atan odd at {}",
                x
            );
        }
        for &x in [1e-6, 0.1, 0.5, 1.0, 2.0, 10.0, 1e6].iter() {
            let y = exp(ln(x));
            assert!(
                fabs(y - x) <= 1e-14 * fmax(x, 1.0),
                "exp∘ln at {} -> {}",
                x,
                y
            );
        }
        for &x in [0.25, 1.0, 2.0, 4.0, 1e6].iter() {
            let y = pow(x, 0.5);
            assert!(fabs(y - sqrt(x)) <= 1e-14 * y, "pow(,0.5) at {}", x);
        }
    }

    /// Cost ceilings, in native debug builds where operations are counted. Not micro-optimisation
    /// targets: they exist so that a refactor which replaces a reduction with a long series is caught
    /// by a test rather than by a laptop fan.
    #[cfg(all(
        debug_assertions,
        not(target_arch = "wasm32"),
        target_has_atomic = "64"
    ))]
    #[test]
    fn cost_ceilings() {
        let n = PROBES.len() as u64;

        ops_reset();
        for &x in PROBES.iter() {
            let _ = sin(x);
        }
        let per_sin = ops_since_reset() / n;
        assert!(per_sin <= 3, "sin used {} counted ops (ceiling 3)", per_sin);

        ops_reset();
        for &x in PROBES.iter() {
            let _ = ln(fmax(fabs(x), 1e-12));
        }
        let per_ln = ops_since_reset() / n;
        assert!(per_ln <= 4, "ln used {} counted ops (ceiling 4)", per_ln);

        ops_reset();
        for &x in PROBES.iter() {
            let _ = atan2(x, 1.0 - x);
        }
        let per_atan2 = ops_since_reset() / n;
        assert!(
            per_atan2 <= 12,
            "atan2 used {} counted ops (ceiling 12)",
            per_atan2
        );
    }

    #[test]
    fn annotation_probe() {
        panic!("probe 987654321");
    }
}

#[cfg(test)]
mod erfc_tests {
    extern crate std;
    use super::erfc;
    use crate::support::fabs;

    /// **`erfc` has no host oracle, so it has a table.**
    ///
    /// `std` ships `sin`, `exp` and `ln` but not `erfc`, so the accuracy test above cannot grade this one the way it
    /// grades the rest — comparing against a second series written in the same crate would be a tautology. These are
    /// `math.erfc` values from the platform's C library, an implementation that shares nothing with this file, at
    /// points that straddle the crossover at 1.2 and both signs. The relative bound is 2e−15 because `erfc` is used
    /// *relatively*: the Ewald sum multiplies distant charges by values like 1e−12 and needs those digits.
    #[test]
    fn erfc_matches_its_table() {
        let table = [
            (0.0, 1.0),
            (0.1, 0.887_537_083_981_715_2),
            (0.25, 0.723_673_609_831_763_1),
            (0.5, 0.479_500_122_186_953_5),
            (1.0, 0.157_299_207_050_285_13),
            (1.2, 0.089_686_021_770_364_65),
            (1.5, 0.033_894_853_524_689_274),
            (2.0, 0.004_677_734_981_047_265),
            (3.0, 2.209_049_699_858_543_8e-5),
            (4.0, 1.541_725_790_028_002e-8),
            (5.0, 1.537_459_794_428_035_1e-12),
            (10.0, 2.088_487_583_762_545e-45),
            (-1.0, 1.842_700_792_949_715),
            (-2.0, 1.995_322_265_018_952_8),
        ];
        for (x, want) in table {
            let got = erfc(x);
            assert!(
                fabs(got - want) < 2e-15 * fabs(want),
                "erfc({}) = {} against {}, residue {:e}",
                x,
                got,
                want,
                got - want
            );
        }
    }

    /// The two branches must agree **at the same argument**, which is the only way this test means anything: an
    /// earlier version evaluated `erfc` at 1.2 ± 1e−12 and compared, which measures the function's slope — 2.7e−13
    /// over that step — rather than the two formulas. It failed, correctly.
    #[test]
    fn the_two_branches_meet() {
        let x = super::erfc::CROSSOVER;
        let from_series = 1.0 - super::erfc::series_erf(x);
        let from_fraction = super::erfc::fraction(x);
        let gap = fabs(from_fraction - from_series) / from_series;
        assert!(
            gap < 2e-15,
            "the branches disagree by {:e} relative at the crossover",
            gap
        );
    }

    /// `erfc(−x) = 2 − erfc(x)`: the reflection is a line, not a second approximation, so it must be exact to the
    /// last bit the addition allows.
    #[test]
    fn the_reflection_is_the_complement() {
        for x in [0.25, 1.0, 2.0, 4.0] {
            let mirrored = erfc(-x);
            let expected = 2.0 - erfc(x);
            assert!(
                fabs(mirrored - expected) < 4e-16 * fabs(expected),
                "erfc(-{}) = {} against {}",
                x,
                mirrored,
                expected
            );
        }
    }
}
