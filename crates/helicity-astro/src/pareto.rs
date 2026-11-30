//! E_par — the Pareto rating (§4.3). The hypervolume improvement a set of contracts contributes
//! to the global front.
//!
//! §4.3: "E_par — Pareto — Hypervolume improvement contributed to the global front on weekly
//! contracts (same epoch, same ephemerides for everyone). Zero-sum-ish, floor-published, so the
//! metric cannot inflate."
//!
//! A contract is a point in two-objective space: `(x, y)`, both maximised. The **Pareto front** is
//! the set of points not dominated by any other — a point dominates another if it is at least as
//! good on both objectives and strictly better on one. The **hypervolume** is the area of the
//! region dominated by the front, bounded by a reference point `(rx, ry)` that is worse than every
//! front point on both objectives. The **marginal contribution** of a point is the hypervolume it
//! alone adds: the total minus the hypervolume of the front without that point.
//!
//! Why hypervolume and not a scalar reduction: §4.3 rule 1 forbids collapsing Esse into a single
//! average, and the same principle applies here. A scalar reduction (e.g. summing Δv) cannot tell
//! a player who dominated the front from one who posted one extreme number. The hypervolume is the
//! proper multi-objective aggregate: it rewards dominating the whole space, not gaming one axis.
//! It is also **zero-sum-ish and floor-published** — the front is shared, so a point that does not
//! make the front contributes nothing, and the metric cannot inflate by adding dominated points.
//!
//! The computation is a pure function of the points and the reference: the same points give the
//! same front, the same hypervolume, and the same contributions on every platform, every run. That
//! determinism is what makes the rating **recomputable** from a verified replay (§4.3 rule 4). No
//! allocation, no hidden state, no clock — the same rules every kernel module follows.
//!
//! The 2D hypervolume formula: sort the front by `x` ascending. Since the front is non-dominated,
//! `y` is non-increasing as `x` increases. The dominated region is then a staircase, and the area
//! is the sum of vertical strips:
//!
//! ```text
//! HV = sum_i (x_i - x_{i-1}) * (y_i - ry),   with x_0 = rx
//! ```
//!
//! A point with `x <= rx` or `y <= ry` contributes nothing — the reference is the floor, and a
//! point at or below it dominates no area. This is the "floor-published" property: the metric is
//! bounded below by the reference and cannot be inflated by points that do not clear it.

use helicity_dmath::is_finite;

/// The maximum number of contract points the kernel accepts. Pinned and folded into
/// [`pareto_design_hash`]. A weekly contract set is small; the cap is a bound, not a target.
pub const PARETO_MAX_POINTS: usize = 64;

/// A contract point in two-objective space, both objectives maximised.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParetoPoint {
    /// The first objective, maximised.
    pub x: f64,
    /// The second objective, maximised.
    pub y: f64,
}

/// The Pareto summary: the count, the front size, and the hypervolume, plus the marginal
/// contribution of each input point.
///
/// `n` is the number of points considered. `n_front` is the number on the Pareto front.
/// `hypervolume` is the total area dominated by the front, bounded by the reference. The
/// `contributions` array holds the marginal contribution of each input point in order: the
/// hypervolume that point alone adds to the front. A point not on the front contributes `0.0`;
/// a point on the front contributes a positive area (or `0.0` if it clears no area past the
/// reference). Every field is `NaN` if any input point is non-finite or the reference is
/// non-finite — a hypervolume of a set with a poisoned point is not a number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParetoSummary {
    /// The number of points considered.
    pub n: usize,
    /// The number of points on the Pareto front.
    pub n_front: usize,
    /// The total hypervolume of the front, bounded by the reference point.
    pub hypervolume: f64,
    /// The marginal contribution of each input point, in order: the hypervolume that point alone
    /// adds to the front. A point not on the front contributes `0.0`.
    pub contributions: [f64; PARETO_MAX_POINTS],
}

impl ParetoSummary {
    /// A refused summary: every field is `NaN` (or zero for the counts). A set with a poisoned
    /// point has no hypervolume.
    fn refused() -> Self {
        Self {
            n: 0,
            n_front: 0,
            hypervolume: f64::NAN,
            contributions: [f64::NAN; PARETO_MAX_POINTS],
        }
    }
}

/// The 2D hypervolume of a Pareto front, given the reference point `(rx, ry)`.
///
/// `front` is the non-dominated set, sorted by `x` ascending (so `y` is non-increasing). The
/// reference `(rx, ry)` is the floor: the area is bounded by it, and points at or below it on
/// either axis contribute nothing. Returns `NaN` if the front is empty or the reference is
/// non-finite.
fn hypervolume(front: &[ParetoPoint], rx: f64, ry: f64) -> f64 {
    // An empty front dominates no area: the hypervolume is zero, not a refusal. A non-finite
    // reference is a refusal — the floor itself is not a number.
    if front.is_empty() {
        return 0.0;
    }
    if !is_finite(rx) || !is_finite(ry) {
        return f64::NAN;
    }
    let mut hv = 0.0;
    let mut prev_x = rx;
    for p in front {
        // A point at or below the reference on either axis clears no area past the floor.
        if p.x > rx && p.y > ry && prev_x < p.x {
            hv += (p.x - prev_x) * (p.y - ry);
            prev_x = p.x;
        }
    }
    hv
}

/// The Pareto front of a set of points: the non-dominated subset, sorted by `x` ascending.
///
/// A point is on the front if no other point has `x >= p.x` and `y >= p.y` with at least one
/// strict. Returns the front in `out` (at most `n` entries), and the count of front points.
fn pareto_front(points: &[ParetoPoint], n: usize, out: &mut [ParetoPoint]) -> usize {
    let mut count = 0;
    for i in 0..n {
        let mut dominated = false;
        for j in 0..n {
            if i == j {
                continue;
            }
            // j dominates i if j is at least as good on both and strictly better on one.
            if points[j].x >= points[i].x
                && points[j].y >= points[i].y
                && (points[j].x > points[i].x || points[j].y > points[i].y)
            {
                dominated = true;
                break;
            }
        }
        if !dominated {
            out[count] = points[i];
            count += 1;
        }
    }
    // Sort the front by x ascending, so y is non-increasing (the staircase the hypervolume sums).
    // A simple insertion sort: the front is small, and it keeps the module allocation-free.
    for i in 1..count {
        let key = out[i];
        let mut j = i;
        while j > 0 && out[j - 1].x > key.x {
            out[j] = out[j - 1];
            j -= 1;
        }
        out[j] = key;
    }
    count
}

/// The E_par Pareto summary of a set of contract points, §4.3.
///
/// Computes the Pareto front, the total hypervolume bounded by the reference `(rx, ry)`, and the
/// marginal contribution of each input point. The marginal contribution of point `i` is the
/// hypervolume the front has with `i` minus the hypervolume the front has without `i`: the area
/// that point alone adds. A point not on the front contributes `0.0` — adding a dominated point
/// changes nothing, which is the "floor-published, cannot inflate" property §4.3 demands.
///
/// `NaN` (a refusal) if any point is non-finite or the reference is non-finite. An empty point set
/// is a valid input: the front is empty, the hypervolume is `0.0`, and there are no contributions.
///
/// The hypervolume is the proper multi-objective aggregate §4.3 rule 1 demands: it rewards
/// dominating the whole space, not gaming one axis, and it cannot be inflated by adding dominated
/// points.
pub fn pareto_summary(points: &[ParetoPoint], n: usize, rx: f64, ry: f64) -> ParetoSummary {
    if n > PARETO_MAX_POINTS {
        return ParetoSummary::refused();
    }
    // Refusal: a non-finite point or a non-finite reference poisons the whole set.
    for p in points.iter().take(n) {
        if !is_finite(p.x) || !is_finite(p.y) {
            return ParetoSummary::refused();
        }
    }
    if !is_finite(rx) || !is_finite(ry) {
        return ParetoSummary::refused();
    }
    let mut front = [ParetoPoint { x: 0.0, y: 0.0 }; PARETO_MAX_POINTS];
    let n_front = pareto_front(points, n, &mut front);
    let total = hypervolume(&front[..n_front], rx, ry);
    // The marginal contribution of each point: recompute the front without it and take the
    // difference. A point not on the front leaves the front unchanged, so its contribution is 0.
    let mut contributions = [0.0f64; PARETO_MAX_POINTS];
    for (i, contribution) in contributions.iter_mut().enumerate().take(n) {
        let mut without = [ParetoPoint { x: 0.0, y: 0.0 }; PARETO_MAX_POINTS];
        let mut count = 0;
        for (j, pt) in points.iter().enumerate().take(n) {
            if j != i {
                without[count] = *pt;
                count += 1;
            }
        }
        let mut front_without = [ParetoPoint { x: 0.0, y: 0.0 }; PARETO_MAX_POINTS];
        let nw = pareto_front(&without[..count], count, &mut front_without);
        let hv_without = hypervolume(&front_without[..nw], rx, ry);
        if is_finite(hv_without) {
            *contribution = total - hv_without;
        } else {
            *contribution = total;
        }
        // A negative contribution is impossible (removing a point cannot increase the front's
        // hypervolume); clamp to zero so a rounding artefact cannot make a contribution negative.
        if *contribution < 0.0 {
            *contribution = 0.0;
        }
    }
    ParetoSummary {
        n,
        n_front,
        hypervolume: total,
        contributions,
    }
}

/// The design hash of the Pareto constants: the point cap. Mixed so a front computed under a
/// different cap is detectable. FNV-1a, the project's standard.
pub fn pareto_design_hash() -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fn mix(hash: &mut u64, v: u64) {
        *hash ^= v;
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    mix(&mut hash, PARETO_MAX_POINTS as u64);
    hash
}
