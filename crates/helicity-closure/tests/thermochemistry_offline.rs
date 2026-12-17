//! H₂ ideal-gas atomization at 298 K, with the external basis available only offline.

use helicity_laws::basis::{read, Basis, BasisSource};
use helicity_laws::contraction::{minimise, modes, placement, solve, Function};
use helicity_laws::gaussian::{kinetic, nuclear, overlap, Primitive};
use helicity_laws::mp2::contracted_correlation;
use helicity_laws::nuclear::Licenced;
use helicity_units::constants::{ATOMIC_MASS_UNIT, K_B, M_E, N_A};
use helicity_units::isotope::H1;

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

fn shell(centre: [f64; 3], basis: &Basis) -> [Function; 2] {
    let mut functions = [Function::new(&[Primitive::s(centre, 1.0)], &[1.0]); 2];
    let count = placement(centre, basis, &mut functions).expect("hydrogen 6-31G placement");
    assert_eq!(
        count,
        2,
        "basis function count residue: {}",
        count as isize - 2
    );
    functions
}

fn atom(basis: &Basis) -> f64 {
    // One electron: solve det(T + V − E S) = 0, with no closed-shell self-repulsion.
    let functions = shell([0.0; 3], basis);
    let integrals = |i: usize, j: usize| {
        let (a, b) = (&functions[i], &functions[j]);
        let (mut s, mut h) = (0.0, 0.0);
        for p in 0..a.count() {
            for q in 0..b.count() {
                let w = a.coefficient(p) * b.coefficient(q);
                let (x, y) = (a.primitive(p), b.primitive(q));
                s += w * overlap(x, y);
                h += w * (kinetic(x, y) + nuclear(x, y, 1.0, [0.0; 3]));
            }
        }
        (s, h)
    };
    let (s00, h00) = integrals(0, 0);
    let (s01, h01) = integrals(0, 1);
    let (s11, h11) = integrals(1, 1);
    let a = s00 * s11 - s01 * s01;
    let b = 2.0 * h01 * s01 - h00 * s11 - h11 * s00;
    let c = h00 * h11 - h01 * h01;
    (-b - (b * b - 4.0 * a * c).sqrt()) / (2.0 * a)
}

fn molecule(basis: &Basis, r: f64, correlated: bool) -> f64 {
    let nuclei = [([0.0; 3], 1.0), ([0.0, 0.0, r], 1.0)];
    let [a, b] = shell(nuclei[0].0, basis);
    let [c, d] = shell(nuclei[1].0, basis);
    let functions = [a, b, c, d];
    if correlated {
        contracted_correlation(&functions, &nuclei, 2, 200).total()
    } else {
        solve(&functions, &nuclei, 2, 200).energy
    }
}

fn compare(label: &str, unit: &str, actual: f64, expected: f64, gate: f64) {
    let residue = actual - expected;
    println!("{label}: {actual:.12} {unit}; PySCF {expected:.12}; residue {residue:+.3e} (gate {gate:.1e})");
    assert!(
        residue.abs() < gate,
        "{label}: residue {residue:+.3e} {unit}, gate {gate:.1e}"
    );
}

#[test]
#[ignore = "requires the local BSE files; set HELICITY_BASIS_DIR"]
fn hydrogen_atomization_at_298_k() {
    let dir = std::env::var("HELICITY_BASIS_DIR").expect("set HELICITY_BASIS_DIR");
    let source =
        OfflineBasis(std::fs::read_to_string(format!("{dir}/6-31g.json")).expect("local 6-31G"));
    let basis = read(&source, 1).expect("hydrogen basis").basis;
    let atom = atom(&basis);
    let joule = helicity_closure::measures::hartree_joule();
    let molar = joule * N_A / 1000.0;
    let rt = 298.0 * K_B * N_A / 1000.0;
    // PySCF 2.15.1, Cartesian 6-31G: ROHF H (spin=1), RHF/MP2 H₂ at the
    // computed distances. Curvature: analytic RHF Hessian, central difference
    // of analytic MP2 gradients (0.0001 bohr). Same isotope and ideal-gas model.
    compare("E(H)", "Ha", atom, -0.498_232_910_729, 5e-9);
    for (label, correlated, oracle_minimum, reference) in [
        (
            "RHF",
            false,
            1.379_423_948_114,
            [
                -1.126827829010,
                0.411659603552,
                0.130362007552,
                342.265403828,
                0.010584771973,
                0.119777235579,
                318.191653609,
            ],
        ),
        (
            "MP2",
            true,
            1.393_713_097_727,
            [
                -1.144140851740,
                0.391947683653,
                0.147675030282,
                387.720738763,
                0.010328242632,
                0.137346787650,
                364.320506231,
            ],
        ),
    ] {
        let energy = |r| molecule(&basis, r, correlated);
        let ([r], e) =
            minimise(|[r]| energy(r), [1.4], [[1.1, 1.8]], 1e-7).expect("interior minimum");
        // PySCF energies minimized independently by SciPy's bounded search.
        compare("equilibrium R", "bohr", r, oracle_minimum, 2e-7);
        let h = 0.002;
        let k = (-energy(r + 2.0 * h) + 16.0 * energy(r + h) - 30.0 * e + 16.0 * energy(r - h)
            - energy(r - 2.0 * h))
            / (12.0 * h * h);
        // At the minimum only the axial stretch costs energy: ∂R/∂z = (−1,+1).
        let mut hessian = [[[[0.0; 3]; 2]; 3]; 2];
        for (i, sign_i) in [-1.0, 1.0].into_iter().enumerate() {
            for (j, sign_j) in [-1.0, 1.0].into_iter().enumerate() {
                hessian[i][2][j][2] = sign_i * sign_j * k;
            }
        }
        let mut lambda = [0.0; 6];
        modes(&hessian, &[H1.value(); 2], &mut lambda);
        let quantum = (lambda[5] * M_E.value() / ATOMIC_MASS_UNIT.value()).sqrt();
        let zpe = 0.5 * quantum;
        let de = 2.0 * atom - e;
        let d0 = de - zpe;
        let atom_translation = 2.0 * 1.5 * rt;
        let molecule_translation = 1.5 * rt;
        let rotation = rt;
        let vibration = quantum * molar / (quantum * molar / rt).exp_m1();
        // H = U + pV; Δn_gas = +1 gives a separate RT, not another kinetic term.
        let enthalpy =
            d0 * molar + atom_translation - molecule_translation - rotation - vibration + rt;
        println!("{label}: R={r:.12} bohr, H={atom:.12} Ha, H₂={e:.12} Ha, k={k:.12} Ha/bohr²");
        println!(
            "D_e={de:.12} Ha = {:.9} kJ/mol; ZPE={zpe:.12} Ha; D_0={d0:.12} Ha",
            de * molar
        );
        println!("kJ/mol: atoms translation +{atom_translation:.9}, molecule translation -{molecule_translation:.9}, ");
        println!("rotation -{rotation:.9}, vibration -{vibration:.9}, pV +{rt:.9}");
        // Allow several times the observed contraction and finite-difference residues;
        // the enthalpy gate covers propagated D_e and ZPE errors without relying on cancellation.
        for ((name, unit, value, gate), expected) in [
            ("E(H₂)", "Ha", e, 1.5e-8),
            ("stretch curvature", "Ha/bohr²", k, 2e-7),
            ("D_e", "Ha", de, 3e-9),
            ("D_e", "kJ/mol", de * molar, 8e-6),
            ("ZPE", "Ha", zpe, 3e-9),
            ("D_0", "Ha", d0, 6e-9),
            ("ΔH(298 K)", "kJ/mol", enthalpy, 2e-5),
        ]
        .into_iter()
        .zip(reference)
        {
            compare(name, unit, value, expected, gate);
        }
        println!(
            "ΔH(298 K)={enthalpy:.9} kJ/mol; residue vs 435.99 = {:+.9} kJ/mol",
            enthalpy - 435.99
        );
    }
    println!("Same-basis PySCF full CI: 385.157233 kJ/mol (diagnostic, not a gate).");
    println!("Basis incompleteness appears larger than residual MP2 correlation or the thermal correction; \
              the remaining gap also includes limitations of the harmonic model.");
}
