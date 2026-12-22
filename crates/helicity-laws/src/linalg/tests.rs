use super::*;
use helicity_dmath::cos;

fn check(m: &Square) {
    let (w, v) = symmetric_eigen(m);
    let n = m.n;
    for (k, &eigenvalue) in w.iter().enumerate() {
        for i in 0..n {
            let av: f64 = (0..n).map(|j| m.get(i, j) * v.get(j, k)).sum();
            assert!(
                fabs(av - eigenvalue * v.get(i, k)) < 1e-10,
                "residual {i} {k}"
            );
        }
        for other in 0..n {
            let dot: f64 = (0..n).map(|i| v.get(i, k) * v.get(i, other)).sum();
            let want = if other == k { 1.0 } else { 0.0 };
            assert!(fabs(dot - want) < 1e-10);
        }
    }
    assert!(w.windows(2).all(|p| p[0] <= p[1]));
}

#[test]
fn eigenpairs_of_a_dense_symmetric_matrix() {
    for n in [1, 2, 3, 7, 40] {
        let mut m = Square::zeros(n);
        for i in 0..n {
            for j in 0..n {
                let v = cos((i * j) as f64 + 0.3) + if i == j { i as f64 * 0.1 } else { 0.0 };
                m.set(i, j, v);
            }
        }
        check(&m);
    }
}

#[test]
fn eigenpairs_of_degenerate_and_diagonal_matrices() {
    check(&Square::identity(5));
    let mut m = Square::zeros(4);
    for i in 0..4 {
        m.set(i, i, [3.0, 1.0, 3.0, -2.0][i]);
    }
    check(&m);
    assert_eq!(symmetric_eigen(&m).0, [-2.0, 1.0, 3.0, 3.0]);
}

#[test]
fn a_linear_system_and_a_singular_one() {
    let mut m = Square::zeros(3);
    for (i, row) in [[0.0, 2.0, 1.0], [1.0, -2.0, -3.0], [-1.0, 1.0, 2.0]]
        .iter()
        .enumerate()
    {
        for (j, v) in row.iter().enumerate() {
            m.set(i, j, *v);
        }
    }
    let x = solve(&m, &[-8.0, 0.0, 3.0]).unwrap();
    for (a, b) in x.iter().zip([-4.0, -5.0, 2.0]) {
        assert!(fabs(a - b) < 1e-12);
    }
    assert!(solve(&Square::zeros(2), &[1.0, 1.0]).is_none());
}
