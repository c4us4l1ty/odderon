//! B3.26: does the mesh error close at a rate? It does not close at a *power-law* rate.
//!
//! B3.25 measured that the `k`-mesh is the tighter constraint on this cell's energy, so the question is not whether to
//! refine it but whether refining it converges, and how fast. The plan was to fit `E(n) = E∞ + A n^{−p}` on three
//! meshes and quote the extrapolated limit with a bar. The gate refuted the model: the two steps fall by a factor at
//! most `ln(4/3)/ln(3/2) ≈ 0.7095`, which is the value the algebraic family takes as `p → 0⁺` and the smallest factor
//! it can produce at all, so no exponent reproduces this pair.
//!
//! Three points cannot say which of the two readings holds — oscillation across Monkhorst–Pack's even/odd split (odd
//! orders contain Γ, even orders are shifted by half a spacing) or a genuinely faster-than-algebraic decay — and the
//! section says so rather than choosing. What the rung *can* say is that the standard estimator has no root here, and
//! that is what it asserts: a Richardson limit computed from three differences that do not close algebraically would
//! be a number with no reach.
//!
//! One `s` shell again, so the density is fixed by `S` and the three numbers carry no mixing history, and a split
//! crude enough that the ladder is about the quadrature of the zone: the same split on every rung, so every
//! difference is the mesh's.

use super::mesh_ladder_tests::rung;
use super::*;
use helicity_dmath::{ln, pow};

/// One reciprocal shell, one image and four quadrature nodes, identical on every rung. Convergence of the Ewald
/// sums is B3.16–B3.20's and is gated there against published numbers; what this ladder must not do is confuse the
/// height of an Ewald truncation with the rate of a mesh refinement.
fn lean() -> Split {
    Split {
        alpha: 1.0,
        images: 1,
        harmonics: 1,
        order: 4,
    }
}

/// The exponent and the limit of `E(n) = E∞ + A n^{−p}` from three mesh orders, by bisection on the ratio of
/// consecutive differences. `None` when the ratio is outside what a power law with a real exponent can produce:
/// below the `p → 0⁺` floor `ln(4/3)/ln(3/2) ≈ 0.7095`, or at or above one (the differences not shrinking), or
/// negative (alternating). The three failures are different, and the gate's message says which happened rather
/// than letting a curve fit absorb them.
fn extrapolate(orders: &[f64; 3]) -> Option<(f64, f64)> {
    let first = orders[1] - orders[0];
    let second = orders[2] - orders[1];
    if first == 0.0 {
        return None;
    }
    let ratio = second / first;
    let floor = ln(4.0 / 3.0) / ln(3.0 / 2.0);
    if !(ratio > floor && ratio < 1.0) {
        return None;
    }
    let shape = |p: f64| (pow(4.0, -p) - pow(3.0, -p)) / (pow(3.0, -p) - pow(2.0, -p));
    let mut low = 0.0;
    let mut high = 40.0;
    for _ in 0..200 {
        let middle = 0.5 * (low + high);
        if shape(middle) < ratio {
            low = middle;
        } else {
            high = middle;
        }
    }
    let p = 0.5 * (low + high);
    let amplitude = second / (pow(4.0, -p) - pow(3.0, -p));
    Some((p, orders[2] - amplitude * pow(4.0, -p)))
}

/// **The ladder closes, and faster than any algebraic rate.** Orders 2, 3 and 4 at one box: each rung settles,
/// the three energies are distinct, and the step from three to four is smaller than the step from two to three —
/// so the quadrature is converging. What fails is the *rate*: the ratio of the two steps is at or below the
/// algebraic floor, `ln(4/3)/ln(3/2)`, which is what `(4^{−p} − 3^{−p})/(3^{−p} − 2^{−p})` tends to as `p → 0⁺`
/// and the smallest value it takes for any `p ≥ 0`. No `n^{−p}` fits these three numbers, so
/// [`extrapolate`] — kept here because it is the estimator the rung tried — returns nothing, and the assertion
/// says that instead of quoting a limit built from a model the data reject.
///
/// The rung can see the floor and not the cause: an alternating pair of steps (the even/odd Monkhorst–Pack split)
/// and a decay faster than algebraic both land below it, and three points cannot separate them.
#[test]
fn the_mesh_ladder_closes_faster_than_a_power_law() {
    let (basis, sites) = cell();
    let side = 5.0;
    let split = lean();
    let mut orders = [0.0f64; 3];
    for (index, order) in [2usize, 3, 4].iter().enumerate() {
        let solved = rung(&basis, &sites, side, *order, split);
        assert!(
            solved.converged,
            "order {order} used {} passes and stopped",
            solved.iterations
        );
        assert!(
            solved.stationarity < 1e-8,
            "order {order}: the returned density is {:.3e} from stationary",
            solved.stationarity
        );
        assert!(
            fabs(solved.electrons - 2.0) < 1e-10,
            "order {order}: the density holds {:.15} electrons",
            solved.electrons
        );
        orders[index] = solved.energy;
    }
    for near in 0..3 {
        for far in (near + 1)..3 {
            let gap = fabs(orders[near] - orders[far]);
            assert!(
                gap > 1e-8,
                "orders {} and {} give {:.15} and {:.15}: the mesh is doing nothing",
                near + 2,
                far + 2,
                orders[near],
                orders[far]
            );
        }
    }
    let coarse = fabs(orders[1] - orders[0]);
    let fine = fabs(orders[2] - orders[1]);
    assert!(
        fine < coarse,
        "orders two to three differ by {coarse:.3e} and three to four by {fine:.3e}: \
             the ladder is not closing"
    );
    let floor = ln(4.0 / 3.0) / ln(3.0 / 2.0);
    let ratio = fine / coarse;
    assert!(
        ratio <= floor,
        "the steps fall by {ratio:.6} against a floor of {floor:.6}: a power law fits, and the \
             claim that none does is wrong"
    );
    assert!(
        extrapolate(&orders).is_none(),
        "the estimator produced an exponent for a pair it cannot fit: its floor is wrong"
    );
}
