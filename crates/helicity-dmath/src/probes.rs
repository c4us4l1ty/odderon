//! The determinism probe surface: the inputs the golden hash is taken over.
//!
//! The array is part of the contract. It is chosen to hit every reduction branch of every function, and
//! changing it changes the golden hash — which is a reviewable one-line diff in `tests/golden.txt`, not a
//! silent change of behaviour.

use super::atan::{atan, atan2};
use super::consts::{FRAC_PI_2, FRAC_PI_4, PI, SQRT_2};
use super::erfc::erfc;
use super::exp::exp;
use super::hyper::{cosh, sinh};
use super::inverse::{acos, asin, clamp_unit};
use super::ln::ln;
use super::pow::pow;
use super::support::{fabs, fmax, sqrt};
use super::trig::{cos, sin, sin_cos};

/// Inputs chosen to hit every reduction branch of every function: negatives, the ±ln2/2 and ±π/4
/// boundaries, subnormal-adjacent magnitudes, and large angles where reduction precision degrades.
///
/// This array is part of the determinism contract. Changing it changes the golden hash, which is a
/// deliberate, reviewed act — not a refactor.
pub const PROBES: [f64; 34] = [
    -1_234.567_8,
    -1e6,
    -745.2,
    -100.0,
    -20.5,
    -7.0,
    -PI,
    -FRAC_PI_2,
    -1.0,
    -FRAC_PI_4,
    -0.5,
    -0.171_572_909_2,
    -1e-9,
    -0.0,
    0.0,
    1e-9,
    0.171_572_909_2,
    0.346_573_590_3, // ln2/2
    0.5,
    FRAC_PI_4,
    0.785_4,
    1.0,
    SQRT_2,
    FRAC_PI_2,
    2.0,
    PI,
    6.0,
    10.0,
    100.0,
    709.0,
    1e6,
    1_234.567_8,
    0.999_999_9,
    1.000_000_1,
];

#[inline]
fn mix(mut h: u64, v: f64) -> u64 {
    h ^= v.to_bits();
    h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^= h >> 29;
    h
}

/// Fold every function over every probe into one 64-bit value.
///
/// This single number is the crate's identity. It is checked three ways:
/// * natively, by `cargo test` in CI;
/// * in wasm, by `tools/determinism.mjs` comparing against the same committed file;
/// * and, once the browser build exists, by a golden-hash test in a headless engine.
///
/// Three platforms, one number. That is what makes an auditable replay (`CREDIBILITY.md` §5) possible
/// rather than aspirational.
pub fn golden_hash() -> u64 {
    let mut h = 0x0DDE_30FF_u64; // arbitrary non-zero seed
    let mut i = 0;
    while i < PROBES.len() {
        let x = PROBES[i];
        h = mix(h, sin(x));
        h = mix(h, cos(x));
        let (s, c) = sin_cos(x);
        h = mix(h, s);
        h = mix(h, c);
        h = mix(h, exp(x * 0.01));
        h = mix(h, ln(fmax(fabs(x), 1e-12)));
        h = mix(h, atan(x));
        h = mix(h, atan2(x, 1.0 - x));
        h = mix(h, pow(fmax(fabs(x), 1e-6), 0.5 + x * 1e-3));
        h = mix(h, sqrt(fabs(x)));
        h = mix(h, cosh(x * 0.1));
        h = mix(h, sinh(x * 0.1));
        h = mix(h, erfc(x * 0.1));
        h = mix(h, acos(clamp_unit(x * 1e-3)));
        h = mix(h, asin(clamp_unit(x * 1e-3)));
        i += 1;
    }
    h
}

/// Number of probes in [`PROBES`]. Exported so the wasm-side checker can assert it is looking at the
/// same probe set it thinks it is.
pub fn probe_count() -> u32 {
    PROBES.len() as u32
}
