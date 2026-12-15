//! E_par — the Pareto rating (Block 13: the hypervolume improvement, §4.3)
//!
//! `helicity_astro::pareto` computes the Pareto front of a set of contract points and the
//! hypervolume it dominates, bounded by a reference point, plus the marginal contribution of each
//! point. The hypervolume is the proper multi-objective aggregate §4.3 demands: it rewards
//! dominating the whole space, not gaming one axis, and it cannot be inflated by adding dominated
//! points. These exports are the ABI the page calls:
//!
//! * `pareto_summary` reads `n` contract points `(x, y)` from linear memory and the reference point
//! `(rx, ry)`, and writes the summary to `out_off` as `3 + n` f64:
//! `[n, n_front, hypervolume, contribution_0, contribution_1, ..., contribution_{n-1}]`.
//! Returns `3 + n` on success, 0 if `n > PARETO_MAX_POINTS`, if any point or the reference is
//! non-finite (a refusal — the page must treat 0 as "no summary," not read a partial result).
//! * `pareto_design_hash` pins the Pareto constants (the point cap) into a u64.

/// The number of f64 fields written by [`crate::pareto::pareto_summary`]: the three scalars (n, n_front,
/// hypervolume) plus the marginal contribution of each of the `n` points.
const PARETO_SUMMARY_FLOATS_BASE: usize = 3;

/// The maximum number of points [`crate::pareto::pareto_summary`] accepts, mirroring the kernel's cap.
const PARETO_MAX_POINTS_WASM: usize = helicity_astro::pareto::PARETO_MAX_POINTS;

/// Read `n` contract points `(x, y)` from linear memory. Returns `None` if `n` exceeds the cap.
fn read_pareto_points(
    x_off: u32,
    y_off: u32,
    n: u32,
) -> Option<[helicity_astro::pareto::ParetoPoint; PARETO_MAX_POINTS_WASM]> {
    let n = n as usize;
    if n > PARETO_MAX_POINTS_WASM {
        return None;
    }
    // SAFETY: bounded by the caller's guarantee, checked against PARETO_MAX_POINTS_WASM above.
    let xs = unsafe { core::slice::from_raw_parts(x_off as *const f64, n) };
    // SAFETY: as above, for the y values.
    let ys = unsafe { core::slice::from_raw_parts(y_off as *const f64, n) };
    let mut arr = [helicity_astro::pareto::ParetoPoint { x: 0.0, y: 0.0 }; PARETO_MAX_POINTS_WASM];
    for i in 0..n {
        arr[i] = helicity_astro::pareto::ParetoPoint { x: xs[i], y: ys[i] };
    }
    Some(arr)
}

/// The E_par Pareto summary of a set of contract points, §4.3.
///
/// Reads `n` points `(x, y)` and the reference `(rx, ry)`, computes the Pareto front, the total
/// hypervolume, and the marginal contribution of each point, and writes `3 + n` f64 to `out_off`:
/// `[n, n_front, hypervolume, contribution_0, ..., contribution_{n-1}]`. Returns `3 + n` on
/// success, 0 if `n` exceeds the cap or any input is non-finite (a refusal).
#[unsafe(no_mangle)]
pub extern "C" fn pareto_summary(
    x_off: u32,
    y_off: u32,
    n: u32,
    rx: f64,
    ry: f64,
    out_off: u32,
) -> u32 {
    let points = match read_pareto_points(x_off, y_off, n) {
        Some(p) => p,
        None => return 0,
    };
    let n = n as usize;
    let s = helicity_astro::pareto::pareto_summary(&points[..n], n, rx, ry);
    // A refusal is a refusal: the kernel returns NaN in the hypervolume, and the ABI reports 0.
    if s.hypervolume.is_nan() {
        return 0;
    }
    let total_floats = PARETO_SUMMARY_FLOATS_BASE + n;
    // SAFETY: the caller guarantees `out_off` points to `3 + n` f64 in linear memory.
    let out = unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, total_floats) };
    out[0] = s.n as f64;
    out[1] = s.n_front as f64;
    out[2] = s.hypervolume;
    for i in 0..n {
        out[PARETO_SUMMARY_FLOATS_BASE + i] = s.contributions[i];
    }
    total_floats as u32
}

/// The design hash of the Pareto constants: the point cap. A front computed under a different cap
/// has a different hash.
#[unsafe(no_mangle)]
pub extern "C" fn pareto_design_hash() -> u64 {
    helicity_astro::pareto::pareto_design_hash()
}
