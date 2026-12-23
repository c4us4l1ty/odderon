use super::*;
use helicity_dmath::fabs;

#[test]
fn quintics_are_integrated_exactly_on_every_interval() {
    let g: Vec<f64> = (0..12)
        .map(|i| {
            let t = i as f64;
            t * t * t * t * t - 3.0 * t * t + 1.0
        })
        .collect();
    let primitive = |t: f64| t * t * t * t * t * t / 6.0 - t * t * t + t;
    for i in 0..11 {
        let want = primitive(i as f64 + 1.0) - primitive(i as f64);
        assert!(
            fabs(interval(&g, i) - want) < 1e-9 * (1.0 + fabs(want)),
            "interval {i}"
        );
    }
}

#[test]
fn hydrogen_density_integrates_and_differentiates() {
    let grid = Grid::new(1e-8, 60.0, 0.01);
    // ∫ 4 r² e^{−2r} dr = 1.
    let f: Vec<f64> = grid
        .r
        .iter()
        .map(|&r| 4.0 * r * r * exp(-2.0 * r))
        .collect();
    assert!(fabs(grid.integrate(&f) - 1.0) < 1e-11);
    let c = grid.cumulative(&f);
    for (i, &r) in grid.r.iter().enumerate() {
        let want = 1.0 - exp(-2.0 * r) * (1.0 + 2.0 * r + 2.0 * r * r);
        assert!(fabs(c[i] - want) < 1e-11, "at r = {r}");
    }
    let d = grid.derivative(&f);
    for (i, &r) in grid.r.iter().enumerate().skip(4).take(grid.len() - 8) {
        let want = 8.0 * r * (1.0 - r) * exp(-2.0 * r);
        assert!(fabs(d[i] - want) < 1e-9 * (1.0 + fabs(want)), "at r = {r}");
    }
}
