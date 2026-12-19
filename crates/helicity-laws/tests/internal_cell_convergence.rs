use helicity_dmath::fabs;
use helicity_laws::contraction::Function;
use helicity_laws::gaussian::Primitive;
use helicity_laws::lattice_four::lattice_four_shells;
use helicity_laws::periodic::Split;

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
        4.0,
        split,
        offsets,
        [0.3, 0.0, 0.0],
        [0.3, 0.0, 0.0],
        [0.3, 0.3, 0.0],
    )
    .expect("the four-centre lattice integral");
    value.real.0 + value.reciprocal.0 + value.background.0
}

#[test]
fn probe_convergence_through_offset_two_at_order_four() {
    let order = 4;
    let t0 = total(0, order);
    let t1 = total(1, order);
    let t2 = total(2, order);
    let correction1 = (t1 - t0) / fabs(t0);
    let correction2 = (t2 - t0) / fabs(t0);
    let increment1 = (t1 - t0) / fabs(t0);
    let increment2 = (t2 - t1) / fabs(t0);
    let ratio = fabs(increment2) / fabs(increment1);
    std::println!(
        concat!(
            "::notice title=internal-cell convergence (order 4)::side 4.0; ",
            "totals offsets 0/1/2 = {:.15e}/{:.15e}/{:.15e}; ",
            "relative corrections = {:.15e}/{:.15e}; ",
            "successive relative increments = {:.15e}/{:.15e}; ratio = {:.15e}"
        ),
        t0,
        t1,
        t2,
        correction1,
        correction2,
        increment1,
        increment2,
        ratio,
    );
    panic!("temporary order-four convergence measurement");
}
