//! The zonal field: `J2`, `J3` and `J4` as one acceleration, and the potential it is the gradient of.
//!
//! Two independent expressions for the same field — the potential and the acceleration — is the cheapest
//! check available, and it is why the potential functions are public rather than a convenience: a test can
//! take a numerical gradient of one and compare it with the other without reaching into the integrator.

use crate::{is_positive_finite, Vec3};

/// Gravitational acceleration from a central body plus its J2, J3, and J4 zonal harmonics, km/s².
///
/// This is the general form. The potential is:
///
/// ```text
/// U = −μ/r · [1 − J2(Rₑ/r)²P₂(s) − J3(Rₑ/r)³P₃(s) − J4(Rₑ/r)⁴P₄(s)]
/// ```
///
/// where `s = z/r` is the sine of the geocentric latitude, `P₂, P₃, P₄` are Legendre polynomials,
/// and `J2, J3, J4` are the signed harmonic coefficients. The acceleration is `a = −∇U`, computed
/// by taking the gradient of the perturbation potential in Cartesian coordinates.
///
/// **Sign convention:** `J2` is a positive magnitude (`EARTH_J2 = +1.0826e-3`), while `J3` and `J4`
/// are signed (`EARTH_J3 = −2.5327e-6`, `EARTH_J4 = −1.6197e-6` for Earth). The formula carries the
/// physical signs; the constants are the measured values. Passing `j3 = 0, j4 = 0` reproduces the
/// J2-only field exactly — see [`accel_j2`] for the convenience wrapper.
///
/// Returns a zero vector for a non-finite or non-positive position magnitude, matching [`accel_j2`].
pub fn accel_zonal(r: Vec3, mu: f64, j2: f64, j3: f64, j4: f64, equatorial_radius: f64) -> Vec3 {
    let rn = r.norm();
    if !is_positive_finite(rn) {
        return Vec3::new(0.0, 0.0, 0.0);
    }
    let r2 = rn * rn;
    let rn3 = r2 * rn;
    let rn5 = r2 * r2 * rn;

    // s = sin(geocentric latitude) = z/r
    let s = r.z / rn;
    let s2 = s * s;
    let s4 = s2 * s2;

    // Point-mass acceleration
    let g = -mu / rn3;

    // Common factors: (Rₑ/r)^n for each harmonic
    let re2 = equatorial_radius * equatorial_radius;
    let re3 = re2 * equatorial_radius;
    let re4 = re3 * equatorial_radius;

    let mut ax = g * r.x;
    let mut ay = g * r.y;
    let mut az = g * r.z;

    // --- J2 term: P₂(s) = (3s² − 1)/2 ---
    // a_J2 = −(3/2) J2 μ Rₑ² / r⁵ · [(1 − 5s²) x̂, (1 − 5s²) ŷ, (3 − 5s²) ẑ]
    if j2 != 0.0 {
        let k2 = -1.5 * j2 * mu * re2 / rn5;
        ax += k2 * (1.0 - 5.0 * s2) * r.x;
        ay += k2 * (1.0 - 5.0 * s2) * r.y;
        az += k2 * (3.0 - 5.0 * s2) * r.z;
    }

    // --- J3 term: P₃(s) = (5s³ − 3s)/2 ---
    // From U = −μ/r · [1 − J3(R/r)³P₃(s) − ...], the J3 perturbation potential is
    // U_J3 = +μ J3 Rₑ³ P₃(s) / r⁴ = +μ J3 Rₑ³ (5s³−3s) / (2r⁴).
    // The acceleration is a = −∇U_J3. Computing the gradient in Cartesian coordinates
    // with s = z/r, ∂s/∂x = −sx/r², ∂s/∂z = (1−s²)/r:
    //
    // ∂U/∂x = μ J3 Rₑ³ / 2 · [(15s²−3)·(−sx/r²) / r⁴ + (5s³−3s)·(−4x/r⁶)]
    //       = −μ J3 Rₑ³ x / (2r⁶) · [(15s²−3)·s + 4(5s³−3s)]
    //       = −μ J3 Rₑ³ x / (2r⁶) · [35s³ − 15s]
    //       = −μ J3 Rₑ³ x · 5s(7s²−3) / (2r⁶)
    // a_x = −∂U/∂x = +μ J3 Rₑ³ x · 5s(7s²−3) / (2r⁶)
    // a_y = same with y.
    //
    // ∂U/∂z = μ J3 Rₑ³ / 2 · [(15s²−3)(1−s²)/r / r⁴ + (5s³−3s)·(−4z/r⁶)]
    //       = −μ J3 Rₑ³ / (2r⁵) · [(15s²−3)(1−s²) − 4s(5s³−3s)]
    //       = −μ J3 Rₑ³ / (2r⁵) · [−35s⁴ + 30s² − 3]
    //       = +μ J3 Rₑ³ (35s⁴−30s²+3) / (2r⁵)
    // a_z = −∂U/∂z = −μ J3 Rₑ³ (35s⁴−30s²+3) / (2r⁵)
    if j3 != 0.0 {
        let fx = 5.0 * s * (7.0 * s2 - 3.0); // 5s(7s²−3)
        let fz = 35.0 * s4 - 30.0 * s2 + 3.0; // 35s⁴−30s²+3
        let rn6 = rn5 * rn;
        ax += mu * j3 * re3 * r.x * fx / (2.0 * rn6);
        ay += mu * j3 * re3 * r.y * fx / (2.0 * rn6);
        az += mu * j3 * re3 * fz / (2.0 * rn5);
    }

    // --- J4 term: P₄(s) = (35s⁴ − 30s² + 3)/8 ---
    // From U = −μ/r · [... − J4(R/r)⁴P₄(s)], the J4 perturbation potential is
    // U_J4 = +μ J4 Rₑ⁴ P₄(s) / r⁵ = +μ J4 Rₑ⁴ (35s⁴−30s²+3) / (8r⁵).
    // The acceleration is a = −∇U_J4. Computing the gradient in Cartesian coordinates
    // with s = z/r, ∂s/∂x = −sx/r², ∂s/∂z = (1−s²)/r:
    //
    // ∂U/∂x = μ J4 Rₑ⁴ / 8 · [(140s³−60s)(−sx/r²) / r⁵ + (35s⁴−30s²+3)(−5x/r⁷)]
    //       = −μ J4 Rₑ⁴ x / (8r⁷) · [(140s³−60s)·s + 5(35s⁴−30s²+3)]
    //       = −μ J4 Rₑ⁴ x / (8r⁷) · [315s⁴ − 210s² + 15]
    //       = −μ J4 Rₑ⁴ x · 15(21s⁴−14s²+1) / (8r⁷)
    // a_x = −∂U/∂x = +μ J4 Rₑ⁴ x · 15(21s⁴−14s²+1) / (8r⁷)
    // a_y = same with y.
    //
    // ∂U/∂z = μ J4 Rₑ⁴ / 8 · [(140s³−60s)(1−s²)/r / r⁵ + (35s⁴−30s²+3)(−5z/r⁷)]
    //       = −μ J4 Rₑ⁴ / (8r⁶) · [(140s³−60s)(1−s²) − 5s(35s⁴−30s²+3)]
    //       = −μ J4 Rₑ⁴ / (8r⁶) · [−315s⁵ + 350s³ − 75s]
    //       = +μ J4 Rₑ⁴ · 5s(63s⁴−70s²+15) / (8r⁶)
    // a_z = −∂U/∂z = −μ J4 Rₑ⁴ · 5s(63s⁴−70s²+15) / (8r⁶)
    if j4 != 0.0 {
        let rn7 = rn5 * r2;
        let rn6 = rn5 * rn;
        let fx4 = 15.0 * (21.0 * s4 - 14.0 * s2 + 1.0); // 15(21s⁴−14s²+1)
        let fz4 = 5.0 * s * (63.0 * s4 - 70.0 * s2 + 15.0); // 5s(63s⁴−70s²+15)
        ax += mu * j4 * re4 * r.x * fx4 / (8.0 * rn7);
        ay += mu * j4 * re4 * r.y * fx4 / (8.0 * rn7);
        az += mu * j4 * re4 * fz4 / (8.0 * rn6);
    }

    Vec3::new(ax, ay, az)
}

/// Gravitational acceleration from a central body plus its J2 oblateness term, km/s².
///
/// `j2` is the **positive magnitude** `1.08263e-3`, matching [`crate::j2::EARTH_J2`]. The sign of the
/// oblateness is carried by the formula, not by the constant — see that constant's documentation for why
/// that choice cost a PR.
///
/// This is a convenience wrapper around [`accel_zonal`] with `j3 = 0, j4 = 0`.
pub fn accel_j2(r: Vec3, mu: f64, j2: f64, equatorial_radius: f64) -> Vec3 {
    accel_zonal(r, mu, j2, 0.0, 0.0, equatorial_radius)
}

/// The J2 contribution to the specific potential energy, km²/s².
///
/// ```text
/// U_J2 = μ J2 Rₑ² / (2 r³) · (3z²/r² − 1)
/// ```
///
/// This exists so a test can assert that the integrator **conserves total energy**, which is the check
/// that makes it a trustworthy reference. It is not optional decoration: an integrator that leaks energy
/// manufactures its own secular drift, and a manufactured drift could sit anywhere — including exactly on
/// top of the secular theory it is supposed to be checking.
///
/// The sign is the interesting part. `State::specific_energy` is documented as the *two-body* energy
/// `v²/2 − μ/r`, and under J2 that quantity is **not** conserved: it oscillates by about 2e-3 relative at
/// LEO over a week, because the oblateness is doing real work on the orbit. The conserved quantity is
/// `v²/2 − μ/r + U_J2`, and getting this wrong in a test produces a confident failure that looks like an
/// integrator bug. It was produced, and it was not an integrator bug.
///
/// Verified by finite-differencing this potential and comparing against [`accel_j2`]: `−∇U_J2` reproduces
/// the oblateness acceleration to 1e-9 relative. That check lives in the test file.
pub fn potential_j2(r: Vec3, mu: f64, j2: f64, equatorial_radius: f64) -> f64 {
    let rn = r.norm();
    if !is_positive_finite(rn) {
        return 0.0;
    }
    let u = (r.z / rn) * (r.z / rn);
    mu * j2 * equatorial_radius * equatorial_radius / (2.0 * rn * rn * rn) * (3.0 * u - 1.0)
}

/// The J2+J3+J4 contribution to the specific potential energy, km²/s².
///
/// The perturbation potential for the signed harmonics, derived from
/// `U = −μ/r · [1 − J2(R/r)²P₂(s) − J3(R/r)³P₃(s) − J4(R/r)⁴P₄(s)]`:
///
/// ```text
/// U_J2 =  μ J2 Rₑ² / (2r³) · (3s² − 1)
/// U_J3 =  μ J3 Rₑ³ / (2r⁴) · (5s³ − 3s)
/// U_J4 =  μ J4 Rₑ⁴ / (8r⁵) · (35s⁴ − 30s² + 3)
/// ```
///
/// where `s = z/r`. The total conserved energy under the full zonal field is
/// `v²/2 − μ/r + U_J2 + U_J3 + U_J4`. This is the quantity a test asserts is constant when the
/// integrator runs with all three harmonics on — the same check [`potential_j2`] enables for J2 alone,
/// extended to the full field this module integrates.
///
/// Verified by finite-differencing against [`accel_zonal`] in the test file: `−∇U_zonal` reproduces the
/// full zonal acceleration (J2+J3+J4) to 1e-9 relative.
pub fn potential_zonal(r: Vec3, mu: f64, j2: f64, j3: f64, j4: f64, equatorial_radius: f64) -> f64 {
    let rn = r.norm();
    if !is_positive_finite(rn) {
        return 0.0;
    }
    let s = r.z / rn;
    let s2 = s * s;
    let s3 = s2 * s;
    let s4 = s2 * s2;
    let re2 = equatorial_radius * equatorial_radius;
    let re3 = re2 * equatorial_radius;
    let re4 = re3 * equatorial_radius;

    let u2 = mu * j2 * re2 / (2.0 * rn * rn * rn) * (3.0 * s2 - 1.0);
    let u3 = mu * j3 * re3 / (2.0 * rn * rn * rn * rn) * (5.0 * s3 - 3.0 * s);
    let u4 = mu * j4 * re4 / (8.0 * rn * rn * rn * rn * rn) * (35.0 * s4 - 30.0 * s2 + 3.0);
    u2 + u3 + u4
}

/// The state derivative: `(v, a)`.
///
/// Uses [`accel_zonal`] so the integrator can step under the full J2+J3+J4 field. The J2-only
/// variant [`integrate_j2`] is a wrapper that passes `j3 = 0, j4 = 0`.
pub(super) fn deriv_zonal(s: [f64; 6], mu: f64, j2: f64, j3: f64, j4: f64, re: f64) -> [f64; 6] {
    let a = accel_zonal(Vec3::new(s[0], s[1], s[2]), mu, j2, j3, j4, re);
    [s[3], s[4], s[5], a.x, a.y, a.z]
}

/// The state derivative for J2 only. Kept so [`integrate_j2`] does not need to thread `j3, j4`
/// through every stage.
pub(super) fn deriv(s: [f64; 6], mu: f64, j2: f64, re: f64) -> [f64; 6] {
    let a = accel_j2(Vec3::new(s[0], s[1], s[2]), mu, j2, re);
    [s[3], s[4], s[5], a.x, a.y, a.z]
}
