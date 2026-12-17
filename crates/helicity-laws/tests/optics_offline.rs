//! Lorentz–Lorenz estimate from the static, isolated-molecule response.

use helicity_laws::basis::{read, Basis, BasisSource};
use helicity_laws::contraction::{placement, solve, solve_in_field, Function};
use helicity_laws::gaussian::Primitive;
use helicity_laws::nuclear::Licenced;
use helicity_units::constants::{ALPHA_INV, ATOMIC_MASS_UNIT, C, H_BAR, M_E, N_A};
use helicity_units::isotope::{H1, O16};

struct OfflineBasis(String);

impl Licenced for OfflineBasis {
    fn redistributable(&self) -> bool {
        false
    }
}

impl BasisSource for OfflineBasis {
    fn dataset(&self) -> &'static str {
        "bse-offline-gate"
    }
    fn revision(&self) -> &'static str {
        "2018-06-19"
    }
    fn text(&self) -> &str {
        &self.0
    }
}

fn append(out: &mut Vec<Function>, centre: [f64; 3], basis: &Basis) {
    let mut room = [Function::new(&[Primitive::s(centre, 1.0)], &[1.0]); 16];
    let count = placement(centre, basis, &mut room).expect("place basis");
    out.extend_from_slice(&room[..count]);
}

#[test]
#[ignore = "requires the local BSE files; set HELICITY_BASIS_DIR"]
fn water_static_response_in_the_lorentz_lorenz_model() {
    // NBS J. Res. 19, p. 347 (1937), consulted 2026-12-15:
    // https://nvlpubs.nist.gov/nistpubs/jres/19/jresv19n3p347_A1b.pdf
    // Rounding the tabulated 0.997044 g/cm³ and sodium D-line n=1.33251 at 25 °C.
    let density_kg_m3 = 997.0;
    let measured_n = 1.333_f64;
    let bohr_m = H_BAR * ALPHA_INV.value() / (M_E.value() * C);
    // Use the explicit H₂¹⁶O molar mass as a proxy for ordinary water; ρ/M is mol/m³.
    let molar_mass = (2.0 * H1.value() + O16.value()) * ATOMIC_MASS_UNIT.value() * N_A;
    let number_density = density_kg_m3 / molar_mass * N_A;
    // α_SI/(4πε₀) = α_au·a₀³. The resulting Lorentz–Lorenz factor is dimensionless.
    let scale = 4.0 * std::f64::consts::PI / 3.0 * number_density * bohr_m.powi(3);
    let index = |alpha: f64| {
        let l = scale * alpha;
        ((1.0_f64 + 2.0 * l) / (1.0 - l)).sqrt()
    };
    let n2 = measured_n * measured_n;
    let required = (n2 - 1.0) / (n2 + 2.0) / scale;
    println!("25 °C: ρ={density_kg_m3} kg/m³; N={number_density:.9e} m⁻³; n={measured_n} needs α={required:.9} a.u.");

    let dir = std::env::var("HELICITY_BASIS_DIR").expect("set HELICITY_BASIS_DIR");
    // Match the existing PySCF finite-field reference geometry, not a separately relaxed geometry.
    let r = 98.93 / 52.917_721_054_4;
    let half = (100.02_f64 / 2.0).to_radians();
    let (x, y) = (r * half.sin(), -r * half.cos());
    let nuclei = [([0.0; 3], 8.0), ([x, y, 0.0], 1.0), ([-x, y, 0.0], 1.0)];
    // PySCF 2.15.1, RHF/cart, conv_tol=1e-12, hcore + F·int1e_r, ±0.001 a.u.
    for (name, oracle, independent_n) in [
        (
            "sto-3g",
            [5.505_859_122, 2.565_591_544, 0.040_047_183],
            1.085_262_016_610,
        ),
        (
            "6-31g",
            [7.244_538_750, 5.107_235_495, 1.339_991_684],
            1.145_801_721_203,
        ),
    ] {
        let source = OfflineBasis(
            std::fs::read_to_string(format!("{dir}/{name}.json")).expect("local basis"),
        );
        let oxygen = read(&source, 8).expect("oxygen").basis;
        let hydrogen = read(&source, 1).expect("hydrogen").basis;
        let mut functions = Vec::new();
        append(&mut functions, nuclei[0].0, &oxygen);
        append(&mut functions, nuclei[1].0, &hydrogen);
        append(&mut functions, nuclei[2].0, &hydrogen);
        let zero = solve(&functions, &nuclei, 10, 200).energy;
        let delta = 1e-3;
        let mut sum = 0.0;
        for axis in 0..3 {
            let mut field = [0.0; 3];
            field[axis] = delta;
            let plus = solve_in_field(&functions, &nuclei, 10, 200, field).energy;
            field[axis] = -delta;
            let minus = solve_in_field(&functions, &nuclei, 10, 200, field).energy;
            sum += -(plus - 2.0 * zero + minus) / (delta * delta);
        }
        let mean = sum / 3.0;
        let oracle_mean = oracle.iter().sum::<f64>() / 3.0;
        let actual = index(mean);
        let expected = index(oracle_mean);
        let residue = actual - expected;
        // Independent Python conversion divides mass density by mass per molecule directly.
        let conversion_residue = expected - independent_n;
        println!("{name} Python SI conversion residue {conversion_residue:+.3e}");
        assert!(
            conversion_residue.abs() < 1e-10,
            "{name}: conversion residue {conversion_residue:+.3e}"
        );
        println!(
            "{name} α_mean: {mean:.9} a.u.; PySCF {oracle_mean:.9}; residue {:+.3e} a.u.",
            mean - oracle_mean
        );
        println!("{name} n={actual:.10}; PySCF n={expected:.10}; residue {residue:+.3e}");
        println!(
            "{name}: Δn vs measured {:+.9}; PySCF Δn {:+.9}",
            actual - measured_n,
            expected - measured_n
        );
        assert!(
            residue.abs() < 2e-7,
            "{name}: refractive index residue {residue:+.3e}"
        );
        assert!(
            actual < measured_n,
            "{name}: measured residue {:+.3e}",
            actual - measured_n
        );
    }
    // Same PySCF setup, with only diffuse functions added to 6-31G. This is an
    // oracle-only diagnostic: no third basis file is loaded or shipped by the kernel.
    let diffuse = 5.934_817_305;
    println!(
        "PySCF 6-31++G α_mean={diffuse:.9} a.u.; n={:.9}; Δn={:+.9}",
        index(diffuse),
        index(diffuse) - measured_n
    );
}
