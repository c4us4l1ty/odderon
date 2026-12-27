use helicity_dmath::fabs;
use helicity_laws::contraction::Function;
use helicity_laws::gaussian::Primitive;
use helicity_laws::lattice_four::lattice_four_shells;
use helicity_laws::periodic::{Lattice, Split};

fn total(offsets: i32, order: usize) -> f64 {
    let shell = |centre: [f64; 3]| Function::new(&[Primitive::s(centre, 0.8)], &[1.0]);
    let a = shell([0.0, 0.0, 0.0]);
    let b = shell([0.55, 0.0, 0.0]);
    let c = shell([0.0, 0.45, 0.0]);
    let d = shell([0.25, 0.25, 0.25]);
    let split = Split {
        alpha: 1.0,
        images: 1,
        harmonics: 1,
        order,
    };
    let value = lattice_four_shells(
        &a,
        &b,
        &c,
        &d,
        &Lattice::cubic(4.0),
        split,
        offsets,
        [0.3, 0.0, 0.0],
        [0.3, 0.0, 0.0],
        [0.3, 0.3, 0.0],
    )
    .expect("the four-centre lattice integral");
    value.real.0 + value.reciprocal.0 + value.background.0
}

/// Order four is a deliberate cost fallback, not the quadrature order used by the ladder's other gates.
/// The offset-pair counts grow as `(2o + 1)^6`: 1, 729, 15,625, and 117,649 for offsets 0 through 3.
#[test]
fn order_four_internal_cell_increment_is_small_by_offset_two() {
    let order = 4;
    let t0 = total(0, order);
    let t1 = total(1, order);
    let t2 = total(2, order);
    let denominator = fabs(t0);
    let correction1 = fabs(t1 - t0) / denominator;
    let correction2 = fabs(t2 - t0) / denominator;
    let increment1 = fabs(t1 - t0) / denominator;
    let increment2 = fabs(t2 - t1) / denominator;
    let ratio = increment2 / increment1;
    // Bracketed on the converged value, not the order-4 one: orders 12, 24 and 48 agree on a correction of
    // 1.974254e-2, and order 4 sits 4e-4 relative above it at 1.975020e-2. The bracket this replaced
    // (2.0e-2 to 2.1e-2) was pinned under the single-piece screened quadrature, whose order-4 error on the
    // far internal images shifted the apparent correction by more than the bracket's width — it measured
    // that error, not the offset convergence this test is about.
    assert!(
        correction1 > 1.97e-2 && correction1 < 1.98e-2,
        "order 4 offset-1 correction is {correction1:.12e}"
    );
    assert!(
        correction2 > 1.97e-2 && correction2 < 1.98e-2,
        "order 4 offset-2 correction is {correction2:.12e}"
    );
    assert!(
        ratio > 1.0e-9 && ratio < 1.0e-7,
        "order 4 offset-2 increment / offset-1 increment is {ratio:.12e}"
    );
}
