use helicity_astro::lambert::lambert_rev;
use helicity_astro::transfer::{
    departure_window, transfer_plan, transfer_window_s, OrbitalElements, WindowError, WindowPoint,
};
use helicity_astro::{propagate, Elements};

const MU: f64 = 398_600.0;
const A: f64 = 7_000.0;
const B: f64 = 12_000.0;

fn orbit(radius: f64, phase: f64) -> Elements {
    Elements {
        p: radius,
        e: 0.0,
        i: 0.0,
        raan: 0.0,
        argp: 0.0,
        nu: phase,
        degeneracy: Default::default(),
    }
}

fn geometry() -> (Elements, Elements, f64, f64, f64) {
    let dep = OrbitalElements {
        a_km: A,
        e: 0.0,
        i_rad: 0.0,
    };
    let arr = OrbitalElements { a_km: B, ..dep };
    let plan = transfer_plan(&dep, &arr, MU).unwrap();
    let phase = plan.phase_angle_rad + 0.4;
    let opening = transfer_window_s(&dep, &arr, phase, MU);
    (
        orbit(A, 0.0),
        orbit(B, phase),
        opening,
        plan.transfer_time_s,
        plan.dv_total_km_s,
    )
}

#[test]
fn refinement_approaches_hohmann_from_above() {
    let (dep, arr, opening, time, hohmann) = geometry();
    let mut previous = f64::INFINITY;
    for steps in [25, 49, 97] {
        let mut grid = vec![None; steps * steps];
        let range = [opening - 101.0, opening + 99.0];
        let tof = [time - 81.0, time + 79.0];
        let scan = departure_window(&dep, &arr, MU, 0.0, tof, range, steps, &mut grid).unwrap();
        let error = scan.best.dv_km_s - hohmann;
        let spacing = 200.0 / (steps - 1) as f64;
        println!("printed, not pinned: steps={steps}, Hohmann={hohmann:.12}, best={:?}, excess={error:e}", scan.best);
        assert_eq!(scan.evaluated, steps * steps);
        assert!(scan.best.dv_km_s <= previous);
        assert!(error >= 0.0);
        // At the apses the impulse magnitudes are stationary. Scale the quadratic
        // sampling error by orbital speed and the squared angle swept per grid step.
        let speed = (MU / A).sqrt();
        let angular_step = speed / A * spacing;
        assert!(error < 8.0 * speed * angular_step * angular_step);
        println!(
            "printed, not pinned: phase opening={opening}, epoch error={} s",
            scan.best.departure_s - opening
        );
        assert!((scan.best.departure_s - opening).abs() <= spacing);
        previous = scan.best.dv_km_s;
    }
}

#[test]
fn long_flight_grid_selects_a_multi_rev_branch() {
    let (dep, arr, opening, time, _) = geometry();
    let mut grid = [None; 25];
    let orbit_period = helicity_astro::period(B, MU);
    let n_dep = (MU / (A * A * A)).sqrt();
    let n_arr = (MU / (B * B * B)).sqrt();
    let extra_turns = 2.0;
    let dt = (1.0 + 2.0 * extra_turns) * time;
    let shift = n_arr * (dt - time) / (n_dep - n_arr);
    let epoch = opening + shift;
    let scan = departure_window(
        &dep,
        &arr,
        MU,
        0.0,
        [dt - 15.0, dt + 15.0],
        [epoch - 10.0, epoch + 20.0],
        5,
        &mut grid,
    )
    .unwrap();
    let mut multi = 0;
    for point in scan.grid.iter().flatten().filter(|p| p.revolutions > 0) {
        let a = propagate(&dep.to_state(MU), point.departure_s, MU).state;
        let b = propagate(&arr.to_state(MU), point.departure_s + point.tof_s, MU).state;
        let t = lambert_rev(a.r, b.r, point.tof_s, MU, point.revolutions, point.branch).unwrap();
        let dv = (t.v1 - a.v).norm() + (t.v2 - b.v).norm();
        assert_eq!(dv.to_bits(), point.dv_km_s.to_bits());
        multi += 1;
    }
    println!(
        "printed, not pinned: {multi} multi-rev cells; arrival period={orbit_period}; best={:?}",
        scan.best
    );
    assert!(multi > 0);
    assert!(scan.best.revolutions > 0);
}

fn bits(p: WindowPoint) -> ([u64; 7], u32, helicity_astro::lambert::Branch) {
    (
        [
            p.departure_s.to_bits(),
            p.tof_s.to_bits(),
            p.dv_km_s.to_bits(),
            p.departure.v_inf_km_s.to_bits(),
            p.departure.c3_km2_s2.to_bits(),
            p.arrival.v_inf_km_s.to_bits(),
            p.arrival.c3_km2_s2.to_bits(),
        ],
        p.revolutions,
        p.branch,
    )
}

#[test]
fn common_rotation_preserves_cost_and_relative_phase() {
    let (dep, arr, opening, time, _) = geometry();
    let mut first = [None; 81];
    let mut second = [None; 81];
    let scan = |d: &Elements, a: &Elements, grid: &mut [Option<WindowPoint>]| {
        departure_window(
            d,
            a,
            MU,
            0.0,
            [time - 81.0, time + 79.0],
            [opening - 101.0, opening + 99.0],
            9,
            grid,
        )
        .unwrap()
        .best
    };
    let a = scan(&dep, &arr, &mut first);
    let angle = 0.6;
    let b = scan(
        &orbit(A, dep.nu + angle),
        &orbit(B, arr.nu + angle),
        &mut second,
    );
    // A common spatial rotation changes longitude, not relative phase or clock epoch.
    // A time shift instead advances the two phases at their different mean motions.
    println!("printed, not pinned: common rotation={angle}; best before={a:?}; after={b:?}");
    assert!((a.dv_km_s - b.dv_km_s).abs() < 1e-9);
    assert_eq!(a.departure_s.to_bits(), b.departure_s.to_bits());
    assert_eq!(a.tof_s.to_bits(), b.tof_s.to_bits());
}

#[test]
fn scan_is_bitwise_deterministic() {
    let (dep, arr, opening, time, _) = geometry();
    let mut first = [None; 81];
    let mut second = [None; 81];
    let scan = |grid| {
        departure_window(
            &dep,
            &arr,
            MU,
            0.0,
            [time - 81.0, time + 79.0],
            [opening - 101.0, opening + 99.0],
            9,
            grid,
        )
        .unwrap()
    };
    let a = scan(&mut first);
    let b = scan(&mut second);
    assert_eq!(a.evaluated, b.evaluated);
    assert_eq!(bits(a.best), bits(b.best));
    assert!(a
        .grid
        .iter()
        .map(|p| p.map(bits))
        .eq(b.grid.iter().map(|p| p.map(bits))));
    println!(
        "printed, not pinned: {} cells bitwise identical",
        a.evaluated
    );
}

#[test]
fn invalid_inputs_refuse_with_typed_errors() {
    use WindowError::*;
    let (dep, arr, _, _, _) = geometry();
    let check = |d: &Elements, a: &Elements, mu, tof, range, steps, expected| {
        let mut grid = [None; 4];
        let err = departure_window(d, a, mu, 0.0, tof, range, steps, &mut grid).unwrap_err();
        println!("printed, not pinned: refusal={err:?}");
        assert_eq!(err, expected);
    };
    for tof in [
        [0.0, 2.0],
        [-1.0, 2.0],
        [1.0, f64::INFINITY],
        [f64::NAN, 2.0],
        [2.0, 1.0],
        [2.0, 2.0],
    ] {
        check(&dep, &arr, MU, tof, [0.0, 1.0], 2, InvalidRange);
    }
    for range in [[1.0, 0.0], [0.0, 0.0]] {
        check(&dep, &arr, MU, [1.0, 2.0], range, 2, InvalidRange);
    }
    for mu in [0.0, -MU, f64::NAN] {
        check(&dep, &arr, mu, [1.0, 2.0], [0.0, 1.0], 2, InvalidMu);
    }
    check(
        &Elements { e: 1.0, ..dep },
        &arr,
        MU,
        [1.0, 2.0],
        [0.0, 1.0],
        2,
        InvalidOrbit,
    );
    check(
        &dep,
        &Elements { e: 1.1, ..arr },
        MU,
        [1.0, 2.0],
        [0.0, 1.0],
        2,
        InvalidOrbit,
    );
    check(&dep, &arr, MU, [1.0, 2.0], [0.0, 1.0], 1, InvalidSteps);
    check(&dep, &arr, MU, [1.0, 2.0], [0.0, 1.0], 3, GridCapacity);
    check(
        &dep,
        &Elements { i: 0.1, ..arr },
        MU,
        [1.0, 2.0],
        [0.0, 1.0],
        2,
        NotCoplanar,
    );
}

#[test]
fn phase_advance_shifts_the_window_back_in_time() {
    let (dep, arr, opening, time, _) = geometry();
    let advance = 30.0;
    let dep_advanced = orbit(A, dep.nu + advance * (MU / (A * A * A)).sqrt());
    let arr_advanced = orbit(B, arr.nu + advance * (MU / (B * B * B)).sqrt());
    let mut grid = [None; 81];
    let mut scan = |d: &Elements, a: &Elements, shift: f64| {
        departure_window(
            d,
            a,
            MU,
            0.0,
            [time - 81.0, time + 79.0],
            [opening - 101.0 + shift, opening + 99.0 + shift],
            9,
            &mut grid,
        )
        .unwrap()
        .best
    };
    let a = scan(&dep, &arr, 0.0);
    let b = scan(&dep_advanced, &arr_advanced, -advance);
    let shift = b.departure_s - a.departure_s;
    println!("printed, not pinned: phase advance={advance} s; window shift={shift} s");
    assert!((shift + advance).abs() < 1e-9);
    assert!((a.dv_km_s - b.dv_km_s).abs() < 1e-9);
}

#[test]
fn revolution_budget_refuses_a_truncated_optimum() {
    let (dep, arr, _, time, _) = geometry();
    let mut grid = [None; 4];
    let result = departure_window(
        &dep,
        &arr,
        MU,
        0.0,
        [30.0 * time, 31.0 * time],
        [0.0, 1.0],
        2,
        &mut grid,
    );
    let error = result.unwrap_err();
    println!("printed, not pinned: long-flight budget refusal={error:?}");
    assert_eq!(error, WindowError::RevolutionCapacity);
}

#[test]
fn endpoint_excesses_match_apsidal_energy_and_momentum() {
    // A half ellipse has zero radial velocity at both ends. Equating the two
    // endpoint energies gives h² = 2μr1r2/(r1+r2), independently of Lambert.
    let a = (A + B) / 2.0;
    let tof = std::f64::consts::PI * (a * a * a / MU).sqrt();
    let phase = std::f64::consts::PI - tof * (MU / (B * B * B)).sqrt();
    let h = (2.0 * MU * A * B / (A + B)).sqrt();
    let mut grid = [None; 4];
    let scan = departure_window(
        &orbit(A, 0.0),
        &orbit(B, phase),
        MU,
        0.0,
        [tof, tof + 1.0],
        [0.0, 1.0],
        2,
        &mut grid,
    )
    .unwrap();
    let point = scan.grid[0].unwrap();
    assert_eq!(point.revolutions, 0);
    for (label, r, excess) in [
        ("departure", A, point.departure),
        ("arrival", B, point.arrival),
    ] {
        let expected = (h / r - (MU / r).sqrt()).abs();
        let c3 = expected * expected;
        println!(
            "printed, not pinned: {label} v∞={} vs {expected}, C3={} vs {c3}",
            excess.v_inf_km_s, excess.c3_km2_s2
        );
        assert!((excess.v_inf_km_s - expected).abs() < 1e-12);
        assert!((excess.c3_km2_s2 - c3).abs() < 1e-12);
    }
}

#[test]
fn permuting_cells_preserves_the_canonical_winner_and_hash() {
    use helicity_astro::transfer::{best_window_point, window_table_hash};
    let (dep, arr, opening, time, _) = geometry();
    let mut grid = [None; 81];
    let scan = departure_window(
        &dep,
        &arr,
        MU,
        0.0,
        [time - 81.0, time + 79.0],
        [opening - 101.0, opening + 99.0],
        9,
        &mut grid,
    )
    .unwrap();
    let expected = scan.best;
    let hash = scan.table_hash;
    grid.reverse();
    grid.rotate_left(13);
    let permuted = best_window_point(&grid).unwrap();
    assert_eq!(bits(permuted), bits(expected));
    assert_eq!(window_table_hash(&grid), hash);
    // Force an exact cost tie. A first-encountered reducer would choose the later point.
    let later = WindowPoint {
        departure_s: expected.departure_s + 1.0,
        ..expected
    };
    let tied = [Some(later), None, Some(expected)];
    assert_eq!(bits(best_window_point(&tied).unwrap()), bits(expected));
    assert!(grid.iter().flatten().all(|p| p.dv_km_s >= expected.dv_km_s));
    let altered = WindowPoint {
        arrival: helicity_astro::transfer::WindowExcess {
            c3_km2_s2: expected.arrival.c3_km2_s2 + 1.0,
            ..expected.arrival
        },
        ..expected
    };
    assert_ne!(
        window_table_hash(&[Some(expected)]),
        window_table_hash(&[Some(altered)])
    );
    println!("printed, not pinned: permuted table hash={hash:016x}, canonical best={expected:?}");
}

#[test]
fn quadratic_grid_fit_predicts_unseen_refinement() {
    let (dep, arr, opening, time, hohmann) = geometry();
    // Odd refinement keeps the optimum at the same subcell phase instead of
    // fitting a mixture of changing offsets and truncation order.
    let measure = |intervals: usize| {
        let steps = intervals + 1;
        let mut grid = vec![None; steps * steps];
        let scan = departure_window(
            &dep,
            &arr,
            MU,
            0.0,
            [time - 90.0, time + 70.0],
            [opening - 90.0, opening + 70.0],
            steps,
            &mut grid,
        )
        .unwrap();
        let excess = scan.best.dv_km_s - hohmann;
        assert!(excess > 0.0);
        println!("printed, not pinned: intervals={intervals}, excess={excess:e}");
        ((160.0 / intervals as f64).ln(), excess.ln())
    };
    let fit = [measure(8), measure(24), measure(72)];
    let x_mean = fit.iter().map(|p| p.0).sum::<f64>() / 3.0;
    let y_mean = fit.iter().map(|p| p.1).sum::<f64>() / 3.0;
    let slope = fit
        .iter()
        .map(|(x, y)| (x - x_mean) * (y - y_mean))
        .sum::<f64>()
        / fit.iter().map(|(x, _)| (x - x_mean).powi(2)).sum::<f64>();
    let prediction = (y_mean + slope * ((160.0_f64 / 216.0).ln() - x_mean)).exp();
    let actual = measure(216).1.exp();
    println!(
        "printed, not pinned: fitted order={slope}, predicted={prediction:e}, actual={actual:e}"
    );
    assert!((slope - 2.0).abs() < 0.2);
    assert!((actual / prediction - 1.0).abs() < 0.05);
}

#[test]
fn eccentric_arc_excesses_include_the_arrival_radial_component() {
    // Fix the departure at periapsis to specify the conic: radii and angle alone
    // do not determine a unique Lambert orbit. The arrival angle is short of apoapsis.
    let nu = std::f64::consts::PI - 0.01;
    let e = (B - A) / (A - B * nu.cos());
    let p = A * (1.0 + e);
    let a = p / (1.0 - e * e);
    let anomaly = ((1.0 - e * e).sqrt() * nu.sin()).atan2(e + nu.cos());
    let tof = (anomaly - e * anomaly.sin() + 2.0 * std::f64::consts::TAU) * (a * a * a / MU).sqrt();
    let phase = nu - tof * (MU / (B * B * B)).sqrt();
    let mut grid = [None; 4];
    let scan = departure_window(
        &orbit(A, 0.0),
        &orbit(B, phase),
        MU,
        0.0,
        [tof, tof + 1.0],
        [0.0, 1.0],
        2,
        &mut grid,
    )
    .unwrap();
    let point = scan.grid[0].unwrap();
    assert_eq!(point.revolutions, 2);
    let h = (MU * p).sqrt();
    for (r, angle, excess) in [(A, 0.0, point.departure), (B, nu, point.arrival)] {
        let radial = MU / h * e * angle.sin();
        let tangential = h / r - (MU / r).sqrt();
        let expected = radial.hypot(tangential);
        println!(
            "printed, not pinned: conic r={r}, radial={radial}, v∞={} vs {expected}",
            excess.v_inf_km_s
        );
        assert!((excess.v_inf_km_s - expected).abs() < 1e-12);
        assert!((excess.c3_km2_s2 - expected * expected).abs() < 1e-12);
    }
}
