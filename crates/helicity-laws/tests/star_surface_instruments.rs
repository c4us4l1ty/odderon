//! The M1 gate (luminosity, neutrino fluxes, 1361 W/m² at 1 AU), M5 (the lunar surface) and M6 (instruments,
//! including a clock flown on M0's propagator), against measurements. Run with `--nocapture` to see the numbers.

use helicity_laws::instrument::{
    blackbody_band, clock_rate, fit_temperature, poisson, Bolometer, Clock, L_G,
};
use helicity_laws::neutrino::{self, Source};
use helicity_laws::planck::Cdf;
use helicity_laws::star::{self, Shell, AU_M, SOLAR_RADIUS_M, STEFAN_BOLTZMANN};
use helicity_laws::surface;
use helicity_laws::Rng;
use helicity_state::{Body, NewtonianGravity, System};

/// B23/SF-III GS98 (see `fixtures/README.md`).
const MODEL: &str = include_str!("fixtures/b23-gs98-sf3.dat");
/// Its fluxes at 1 AU, cm⁻² s⁻¹, and their fractional uncertainties, in `star::NEUTRINO_SOURCES` order.
const MODEL_FLUX: [f64; 8] = [
    5.960e10, 1.425e8, 7.950e3, 4.854e9, 5.025e6, 2.795e8, 2.067e8, 5.350e6,
];
const MODEL_ERROR: [f64; 8] = [
    0.005785, 0.01053, 0.305, 0.07438, 0.1255, 0.1598, 0.1804, 0.1968,
];

fn model() -> Vec<Shell> {
    let mut shells = vec![Shell::default(); 512];
    let n = star::read_model(MODEL, &mut shells).expect("the fixture is a model");
    shells.truncate(n);
    shells
}

/// The irradiance at 1 AU from the burned model.
fn sunlight() -> f64 {
    star::irradiance_w_m2(star::burn(&model()).luminosity_w, AU_M)
}

#[test]
fn the_model_is_in_hydrostatic_balance_and_obeys_the_equation_of_state() {
    let shells = model();
    let (mut eos, mut balance, mut electrons) = (0.0f64, 0.0f64, 0.0f64);
    for w in shells.windows(3) {
        let (below, s, above) = (&w[0], &w[1], &w[2]);
        // Below 0.05 R the finite difference of a 6-digit log P is noise, not gravity.
        if s.r_frac < 0.05 || s.r_frac > 0.49 {
            continue;
        }
        eos = eos.max((star::equation_of_state_pa(s) / s.pressure_pa - 1.0).abs());
        let slope = (above.pressure_pa - below.pressure_pa) / (above.r_m - below.r_m);
        let gravity =
            helicity_units::constants::G.value() * s.enclosed_mass_kg * s.rho / (s.r_m * s.r_m);
        balance = balance.max((-slope / gravity - 1.0).abs());
        let n_e = 10f64.powf(s.model_log10_ne) * helicity_units::constants::N_A * 1e6;
        electrons = electrons.max((s.electrons / n_e - 1.0).abs());
    }
    println!(
        "max errors: equation of state {eos:.4}, hydrostatic {balance:.4}, n_e {electrons:.4}"
    );
    assert!(eos < 0.02, "P(ρ, T, X) misses the model by {eos}");
    assert!(balance < 0.01, "dP/dr misses gravity by {balance}");
    assert!(electrons < 0.01, "n_e misses the model by {electrons}");
}

#[test]
fn our_rates_hold_helium_three_at_the_models_value_in_the_core() {
    let shells = model();
    let worst = shells
        .iter()
        .filter(|s| s.r_frac < 0.15)
        .map(|s| (star::he3_equilibrium(s) / s.he3 - 1.0).abs())
        .fold(0.0, f64::max);
    println!("worst ³He equilibrium mismatch for r < 0.15 R: {worst:.4}");
    assert!(worst < 0.01, "{worst}");
}

#[test]
fn m1_the_star_shines_with_the_suns_luminosity() {
    let burned = star::burn(&model());
    let l = burned.luminosity_w;
    let t_eff = star::effective_temperature_k(l, SOLAR_RADIUS_M);
    let s = star::irradiance_w_m2(l, AU_M);
    println!(
        "L = {l:.5e} W (CNO {:.3}%), T_eff = {t_eff:.1} K, irradiance at 1 AU = {s:.1} W/m²",
        100.0 * burned.cno_w / l
    );
    assert!((l / 3.828e26 - 1.0).abs() < 0.004, "L = {l:e}");
    assert!((t_eff - 5772.0).abs() < 6.0, "T_eff = {t_eff}");
    assert!((s / 1361.0 - 1.0).abs() < 0.004, "S = {s}");
}

#[test]
fn m1_neutrino_fluxes_agree_with_the_model_and_with_the_detectors() {
    let burned = star::burn(&model());
    let flux = burned
        .neutrinos_per_s
        .map(|n| star::flux_per_cm2_s(n, AU_M));
    for i in 0..8 {
        let pull = (flux[i] / MODEL_FLUX[i] - 1.0) / MODEL_ERROR[i];
        println!(
            "{:>4}: {:.4e} against {:.4e} ({:+.2}σ)",
            star::NEUTRINO_SOURCES[i],
            flux[i],
            MODEL_FLUX[i],
            pull
        );
        assert!(
            pull.abs() < 1.0,
            "{} is {pull}σ from the model",
            star::NEUTRINO_SOURCES[i]
        );
    }
    // Measured: pp and ⁷Be from Borexino (Nature 562, 505, 2018), ⁸B from SNO (PRC 88, 025501, 2013: 5.25±0.20).
    for (i, measured, sigma) in [
        (0, 6.1e10, 0.5e10),
        (3, 4.99e9, 0.14e9),
        (4, 5.25e6, 0.20e6),
    ] {
        let combined = f64::hypot(sigma, MODEL_ERROR[i] * MODEL_FLUX[i]);
        let pull = (flux[i] - measured) / combined;
        println!(
            "{:>4} against the measurement: {pull:+.2}σ",
            star::NEUTRINO_SOURCES[i]
        );
        assert!(
            pull.abs() < 2.0,
            "{} is {pull}σ from the detector",
            star::NEUTRINO_SOURCES[i]
        );
    }
}

#[test]
fn production_follows_the_models_profile() {
    let shells = model();
    for (source, column) in [(0, 0), (3, 3), (4, 4), (6, 6)] {
        // Cumulative production from the centre, ours and the model's.
        let ours: Vec<f64> = shells
            .iter()
            .map(|s| {
                let r = star::rates(s);
                4.0 * std::f64::consts::PI * s.r_m * s.r_m * star::neutrino_rates(&r)[source]
            })
            .collect();
        let theirs: Vec<f64> = shells.iter().map(|s| s.model_production[column]).collect();
        let cumulative = |f: &[f64]| {
            let mut total = vec![0.0; f.len()];
            for i in 1..f.len() {
                total[i] = total[i - 1]
                    + 0.5 * (f[i] + f[i - 1]) * (shells[i].r_frac - shells[i - 1].r_frac);
            }
            let last = total[f.len() - 2];
            total
                .iter()
                .take(f.len() - 1)
                .map(|x| x / last)
                .collect::<Vec<_>>()
        };
        let worst = cumulative(&ours)
            .iter()
            .zip(cumulative(&theirs))
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        println!(
            "{}: max cumulative difference {worst:.4}",
            star::NEUTRINO_SOURCES[source]
        );
        assert!(worst < 0.01, "{}: {worst}", star::NEUTRINO_SOURCES[source]);
    }
}

#[test]
fn m6_a_bolometer_at_one_au_reads_1361() {
    let bolometer = Bolometer {
        aperture_m2: 5.0e-5,
        absorptance: 0.999,
        nep_w_per_rthz: 1.0e-7,
    };
    let reading = bolometer.read(sunlight(), 10.0, &mut Rng::new(1));
    println!(
        "bolometer: {:.2} ± {:.2} W/m²",
        reading.value, reading.sigma
    );
    assert!((reading.value - 1361.0).abs() < 3.0 * reading.sigma + 0.01 * 1361.0);
}

#[test]
fn m6_a_spectrometer_recovers_the_suns_temperature() {
    let t_eff = star::effective_temperature_k(star::burn(&model()).luminosity_w, SOLAR_RADIUS_M);
    let cdf = Cdf::new();
    let total = sunlight();
    let mut rng = Rng::new(7);
    let detector = Bolometer {
        aperture_m2: 1.0e-4,
        absorptance: 1.0,
        nep_w_per_rthz: 1.0e-7,
    };
    let edges = [
        0.3e-6, 0.4e-6, 0.5e-6, 0.6e-6, 0.8e-6, 1.0e-6, 1.5e-6, 2.5e-6,
    ];
    let bands: Vec<(f64, f64, f64)> = edges
        .windows(2)
        .map(|w| {
            let truth = blackbody_band(&cdf, total, t_eff, w[0], w[1]);
            (w[0], w[1], detector.read(truth, 10.0, &mut rng).value)
        })
        .collect();
    let fitted = fit_temperature(&cdf, &bands, 3000.0, 10_000.0);
    println!("spectrometer: fitted T = {fitted:.0} K (source {t_eff:.0} K)");
    assert!((fitted - t_eff).abs() < 30.0);
}

#[test]
fn m6_a_scintillator_counts_the_neutrinos_borexino_counts() {
    let shells = model();
    // 100 t of pseudocumene, C₉H₁₂.
    let electrons = 1.0e8 / 120.19 * helicity_units::constants::N_A * 66.0;
    let mut rng = Rng::new(3);
    // Borexino (Nature 562, 505, 2018), counts per day per 100 t, stat ⊕ syst.
    for (source, name, measured, sigma, flux_error) in [
        (Source::Pp, "pp", 134.0, 13.0, MODEL_ERROR[0]),
        (Source::Be7, "7Be", 48.3, 1.3, MODEL_ERROR[3]),
        (Source::Pep, "pep", 2.43, 0.40, MODEL_ERROR[1]),
    ] {
        let per_day = neutrino::scatters_per_s(&shells, source, electrons, AU_M) * 86_400.0;
        let survival = neutrino::mean_survival(&shells, source);
        let pull = (per_day - measured) / f64::hypot(sigma, flux_error * per_day);
        let counted = poisson(per_day * 100.0, &mut rng) as f64 / 100.0;
        println!(
            "{name}: P_ee = {survival:.3}, {per_day:.2}/day ({pull:+.2}σ from {measured}), \
             100-day count {counted:.2}/day"
        );
        assert!(pull.abs() < 2.0, "{name}: {per_day} against {measured}");
    }
}

#[test]
fn the_pp_spectrum_has_bahcalls_mean_energy() {
    let end = neutrino::pp_end_point_mev();
    let (mut top, mut norm) = (0.0, 0.0);
    for i in 1..10_000 {
        let e = end * i as f64 / 10_000.0;
        top += e * neutrino::pp_spectrum(e);
        norm += neutrino::pp_spectrum(e);
    }
    println!("end point {end:.4} MeV, mean {:.4} MeV", top / norm);
    assert!((end - 0.420).abs() < 0.001);
    assert!((top / norm - star::MEAN_NEUTRINO_MEV[0]).abs() < 0.002);
}

#[test]
fn m5_the_lunar_equator_is_390_k_at_noon_and_95_k_before_dawn() {
    let s = sunlight();
    let cycle = surface::diurnal_cycle(
        &surface::LUNAR,
        s,
        0.0,
        surface::LUNAR_DAY_S,
        250.0,
        40,
        2880,
    );
    // An independent implementation of the same published regolith (kalast) finds 252.8 K at 0.5 m.
    assert!((cycle.mean_at_depth(0.5) - 252.8).abs() < 1.0);
    let ledger = (cycle.absorbed_w_m2 + surface::LUNAR.geothermal_w_m2) / cycle.emitted_w_m2 - 1.0;
    println!(
        "Moon equator: max {:.1} K, min {:.1} K, noon {:.1} K, ledger residual {ledger:+.4}",
        cycle.max_k(),
        cycle.min_k(),
        cycle.temperature_at(0.5 * surface::LUNAR_DAY_S, surface::LUNAR_DAY_S)
    );
    // Diviner (Williams et al., Icarus 283, 300, 2017): ~387–397 K at noon, ~95 K before dawn.
    assert!(cycle.max_k() > 375.0 && cycle.max_k() < 400.0);
    assert!(cycle.min_k() > 88.0 && cycle.min_k() < 105.0);
    assert!(ledger.abs() < 0.01, "energy in ≠ energy out: {ledger}");
}

#[test]
fn m5_the_far_and_near_resolutions_agree_on_the_energy_budget() {
    let s = sunlight();
    let ground = surface::LUNAR;
    // Near: latitude columns, weighted by cos(latitude) over a hemisphere.
    let (mut emitted, mut weight) = (0.0, 0.0);
    for band in 0..9 {
        let latitude = (band as f64 + 0.5) * std::f64::consts::PI / 18.0;
        let c = surface::diurnal_cycle(&ground, s, latitude, surface::LUNAR_DAY_S, 230.0, 15, 2880);
        emitted += c.emitted_w_m2 * latitude.cos();
        weight += latitude.cos();
    }
    let near = emitted / weight;
    // Far: one disk-average temperature from the hemispheric albedo.
    let t = surface::equilibrium_temperature_k(s, ground.bond_albedo(), ground.emissivity);
    let far = ground.emissivity * STEFAN_BOLTZMANN * t.powi(4);
    println!(
        "Bond albedo {:.4}; far {far:.2} W/m² at {t:.1} K, near {near:.2} W/m²",
        ground.bond_albedo()
    );
    assert!((near / (far + ground.geothermal_w_m2) - 1.0).abs() < 0.01);
}

/// A room dug into a mare sits at the day's mean temperature of the ground around it. The Apollo heat-flow probes
/// measured that: 256 K at 1.30 m at Apollo 17 (20.2° N) and 252 K at 0.83 m at Apollo 15 (26.1° N), ± 5 K
/// (Keihm & Langseth, 1973, as tabulated by Hayne et al. 2017, Table A2). Both sites are mare ground, whose albedo
/// at normal incidence is 0.07.
#[test]
fn m5_a_room_under_a_mare_is_as_warm_as_apollo_found_it() {
    let s = sunlight();
    let mare = surface::Regolith {
        albedo: (0.07, 0.06, 0.25),
        ..surface::LUNAR
    };
    for (site, latitude, depth, measured) in [
        ("Apollo 17", 20.2f64, 1.30, 256.0),
        ("Apollo 15", 26.1, 0.83, 252.0),
    ] {
        let run = |periods| {
            surface::diurnal_cycle(
                &mare,
                s,
                latitude.to_radians(),
                surface::LUNAR_DAY_S,
                250.0,
                periods,
                2880,
            )
        };
        let cycle = run(40);
        let room = cycle.mean_at_depth(depth);
        println!(
            "{site}: {room:.1} K at {depth} m (measured {measured} K), surface mean {:.1} K",
            cycle.mean_k[0]
        );
        assert!((room - measured).abs() < 5.0, "{site}: {room}");
        // Settled: twenty more periods move it by less than 0.2 K.
        assert!((run(60).mean_at_depth(depth) - room).abs() < 0.2);
    }
}

#[test]
fn planck_out_and_back() {
    for t in [95.0, 250.0, 390.0, 5772.0] {
        let b = surface::planck_radiance(t, 10.0e-6);
        assert!((surface::brightness_temperature_k(b, 10.0e-6) / t - 1.0).abs() < 1e-12);
    }
}

/// A GPS satellite flown on the leapfrog for one orbit: its clock gains on a ground clock by the factory offset
/// GPS applies, `4.4647×10⁻¹⁰` (38.6 µs a day; N. Ashby, Living Reviews in Relativity 6, 1, 2003).
#[test]
fn m6_a_clock_in_gps_orbit_gains_38_microseconds_a_day() {
    let gm = 3.986_004_418e14; // Earth's GM, m³ s⁻² (WGS 84)
    let a: f64 = 26_559_700.0; // the GPS semi-major axis, m
    let gravity = NewtonianGravity {
        g: helicity_units::constants::G.value(),
    };
    let earth = Body::at(gm / gravity.g, [0.0; 3], [0.0; 3]);
    let satellite = Body::at(1_000.0, [a, 0.0, 0.0], [0.0, (gm / a).sqrt(), 0.0]);
    let mut orbit = System::new(&gravity, [earth, satellite]).expect("gravity moves momentum");

    let period = 2.0 * std::f64::consts::PI * (a * a * a / gm).sqrt();
    let steps = 4_096;
    let dt = period / f64::from(steps);
    let mut total = 0.0;
    for _ in 0..steps {
        orbit.step(&gravity, dt);
        let [earth, satellite] = orbit.bodies();
        let r2: f64 = (0..3)
            .map(|k| (satellite.position[k] - earth.position[k]).powi(2))
            .sum();
        let v2: f64 = (0..3)
            .map(|k| (satellite.velocity[k] - earth.velocity[k]).powi(2))
            .sum();
        total += clock_rate(gm, r2.sqrt(), v2) * dt;
    }
    // Against the ground clock, which runs at −L_G.
    let offset = total / period + L_G;
    let reading = Clock { allan_1s: 3.0e-12 }.read(offset, 86_400.0, &mut Rng::new(11));
    println!(
        "GPS clock: {:+.5e} ({:+.3} µs/day)",
        reading.value,
        reading.value * 86_400.0e6
    );
    assert!(
        (reading.value - 4.4647e-10).abs() < 2.0e-13,
        "{}",
        reading.value
    );
}
