//! M1's gate on a Sun solved from its mass and composition: structure and evolution from the zero-age main sequence
//! to the present, with the radiative opacities of the Opacity Project.
//!
//!     HELICITY_OPACITY_TABLE=$PWD/data/opacity/GS98.OP17 \
//!       cargo test --release -p helicity-laws --test solar_model -- --ignored --nocapture
//!
//! The table is not in this repository (`data/opacity/README.md`); CI fetches it by commit and checks its digest.
//! Three numbers are tuned, as in every standard solar model — initial helium, initial metals and the mixing length,
//! to today's luminosity, radius and surface `Z/X`. Everything compared below is then a prediction, except the
//! luminosity and irradiance, which the tuning sets.

use helicity_laws::burning::RateTable;
use helicity_laws::evolve::{self, Initial, Resolution, Sun, Targets};
use helicity_laws::neutrino::{self, Source};
use helicity_laws::opacity::Opacity;
use helicity_laws::star::{self, AU_M, SOLAR_RADIUS_M};
use helicity_laws::structure::Physics;

/// B23/SF-III GS98 fluxes at 1 AU, cm⁻² s⁻¹, and their fractional uncertainties (see `fixtures/README.md`).
const MODEL_FLUX: [f64; 8] = [
    5.960e10, 1.425e8, 7.950e3, 4.854e9, 5.025e6, 2.795e8, 2.067e8, 5.350e6,
];
const MODEL_ERROR: [f64; 8] = [
    0.005785, 0.01053, 0.305, 0.07438, 0.1255, 0.1598, 0.1804, 0.1968,
];

fn fluxes(sun: &Sun) -> [f64; 8] {
    let burned = star::burn(&sun.shells());
    core::array::from_fn(|i| star::flux_per_cm2_s(burned.neutrinos_per_s[i], AU_M))
}

#[test]
#[ignore = "needs the OP opacity tables; set HELICITY_OPACITY_TABLE and pass --ignored"]
fn m1_a_sun_from_mass_and_composition() {
    let path = std::env::var("HELICITY_OPACITY_TABLE").expect("HELICITY_OPACITY_TABLE is not set");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let opacity = Opacity::parse(&text).expect("a type-1 opacity table set");
    // The parse's fingerprint: 126 compositions, and the solar centre's opacity.
    assert_eq!(opacity.tables(), 126);
    let centre = opacity.kappa(150.0, 1.57e7, 0.34, 0.0188);
    assert!((centre - 1.215).abs() < 0.005, "κ at the centre {centre}");

    let rates = RateTable::new();
    let mut physics = Physics {
        opacity: &opacity,
        rates: &rates,
        alpha: 1.9,
    };
    // A round textbook guess; the tuning finds its own way from it.
    let first = Initial {
        y: 0.27,
        z: 0.019,
        alpha: 1.8,
    };
    let (sun, runs) = evolve::calibrate(&mut physics, &Targets::SUN, first, &Resolution::STANDARD)
        .expect("the calibration converges");
    let initial = sun.initial;
    let (x, y, z) = sun.surface();
    println!(
        "{runs} evolutions: Y0 {:.5}, Z0 {:.5}, α {:.4} → L {:.5}, R {:.5}, Z/X {:.5}",
        initial.y,
        initial.z,
        initial.alpha,
        sun.luminosity(),
        sun.radius(),
        z / x
    );
    println!(
        "centre: T {:.4e} K, ρ {:.1} g/cm³, X {:.4}; envelope: Y {y:.4} (helioseismic 0.2485±0.0035), \
         base {:.4} R (0.713±0.001)",
        sun.star.ln_t[0].exp(),
        sun.star.rho[0],
        sun.star.abundance[0].h1,
        sun.convection_zone_base()
    );
    // Helioseismology, within 3σ. The fluxes alone passed a diffusion coefficient 30 % low; the base did not.
    assert!((y - 0.2485).abs() < 3.0 * 0.0035, "surface helium {y}");
    let base = sun.convection_zone_base();
    assert!(
        (base - 0.713).abs() < 3.0 * 0.001,
        "convection-zone base {base}"
    );

    // The nuclear luminosity, integrated independently of the structure's energy equation.
    let burned = star::burn(&sun.shells());
    let l = burned.luminosity_w;
    println!("nuclear L {:.5e} W", l);
    assert!((l / 3.828e26 - 1.0).abs() < 2e-3, "nuclear luminosity {l}");
    let irradiance = star::irradiance_w_m2(l, AU_M);
    let t_eff = star::effective_temperature_k(l, SOLAR_RADIUS_M);
    println!("irradiance at 1 AU {irradiance:.2} W/m², T_eff {t_eff:.1} K");
    assert!((irradiance - 1361.0).abs() < 2.0);
    assert!((t_eff - 5772.0).abs() < 5.0);

    let flux = fluxes(&sun);
    for i in 0..8 {
        let pull = (flux[i] / MODEL_FLUX[i] - 1.0) / MODEL_ERROR[i];
        println!(
            "{:>4}: {:.4e} against B23's {:.4e} ({pull:+.2}σ)",
            star::NEUTRINO_SOURCES[i],
            flux[i],
            MODEL_FLUX[i]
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
        let pull = (flux[i] - measured) / f64::hypot(sigma, MODEL_ERROR[i] * MODEL_FLUX[i]);
        println!(
            "{:>4} against the measurement: {pull:+.2}σ",
            star::NEUTRINO_SOURCES[i]
        );
        assert!(pull.abs() < 2.0, "{} is {pull}σ", star::NEUTRINO_SOURCES[i]);
    }
    // What Borexino would count from this Sun, per day per 100 t of pseudocumene.
    let shells = sun.shells();
    let electrons = 1.0e8 / 120.19 * helicity_units::constants::N_A * 66.0;
    for (source, measured, sigma) in [
        (Source::Pp, 134.0, 13.0),
        (Source::Be7, 48.3, 1.3),
        (Source::Pep, 2.43, 0.40),
    ] {
        let per_day = neutrino::scatters_per_s(&shells, source, electrons, AU_M) * 86_400.0;
        let flux_error = match source {
            Source::Pp => MODEL_ERROR[0],
            Source::Be7 => MODEL_ERROR[3],
            Source::Pep => MODEL_ERROR[1],
        };
        let pull = (per_day - measured) / f64::hypot(sigma, flux_error * per_day);
        println!("{source:?}: {per_day:.2}/day ({pull:+.2}σ from {measured})");
        assert!(pull.abs() < 2.0);
    }

    // Time resolution: every step halved moves the answer far less than any uncertainty above.
    let halved = Resolution {
        first_step_yr: 0.5 * Resolution::STANDARD.first_step_yr,
        growth: 1.0 + 0.5 * (Resolution::STANDARD.growth - 1.0),
        max_step_yr: 0.5 * Resolution::STANDARD.max_step_yr,
        ..Resolution::STANDARD
    };
    physics.alpha = initial.alpha;
    let fine = evolve::evolve(&physics, initial, &halved).expect("the finer evolution converges");
    let fine_flux = fluxes(&fine);
    println!(
        "steps {} → {}: L {:+.5}, ⁷Be {:+.5}, ⁸B {:+.5} (relative)",
        sun.steps,
        fine.steps,
        fine.luminosity() / sun.luminosity() - 1.0,
        fine_flux[3] / flux[3] - 1.0,
        fine_flux[4] / flux[4] - 1.0
    );
    assert!((fine.luminosity() / sun.luminosity() - 1.0).abs() < 1e-3);
    assert!((fine_flux[3] / flux[3] - 1.0).abs() < 5e-3);
    assert!((fine_flux[4] / flux[4] - 1.0).abs() < 1e-2);
}
