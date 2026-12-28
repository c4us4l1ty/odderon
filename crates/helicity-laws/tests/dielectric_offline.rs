//! The dielectric instrument against diamond: the WHITE gate of M3.
//!
//! Run with the basis seam and the ignored flag:
//!
//! ```text
//! HELICITY_BASIS_DIR=/path/to/basis cargo test -p helicity-laws --test dielectric_offline -- --ignored --nocapture
//! ```
//!
//! What is pinned, and against what:
//!
//! - The conventional-cell SCF energy against PySCF 2.15.1's periodic RHF at Γ on the same
//!   8-carbon conventional cell (same STO-3G basis, density-fitted): −37.416173675 Ha/atom.
//!   The two programs share no code — PySCF's lattice sums and density fitting against this
//!   tree's Ewald home-cell assembly — so agreement at the 5e−3 Ha/atom level is the periodic
//!   Fock build (the thing `bands_at_points` differentiates) being right, not merely
//!   self-consistent.
//! - The Γ direct gap is positive and of HF/STO-3G scale (diamond's measured indirect gap is
//!   5.47 eV; Hartree–Fock in a minimal basis overestimates gaps, and the gate asserts the sign
//!   and the scale, not the measured value: this test grades the instrument, the measured index
//!   is graded separately).
//!
//! **The cell, stated plainly:** this tree's lattice is simple cubic — translations and
//! reciprocal vectors are `side` along each axis — so diamond is posed in its conventional
//! cubic cell, eight carbons on the fcc-plus-(¼,¼,¼) basis, not in the two-carbon primitive
//! cell, which no cubic posing can represent. (An earlier draft of this gate posed the
//! primitive vectors as if they were a cubic cell; the kinetic-energy signature of the wrong
//! crystal — a factor of four in the diffuse blocks against PySCF — is what caught it. The
//! conventional cell is the honest posing, and it is also the cell PySCF's pin was computed
//! on.)
//!
//! **v1 sampling, stated plainly:** the mesh is order 1 (Γ only). At Γ the band Fock matrix is
//! the SCF's own matrix, so this gate needs no k ≠ 0 exchange builds. Γ of the conventional
//! cell folds to Γ plus the three X points of the primitive Brillouin zone, so the
//! "Γ-sampled" spectrum carries four primitive-cell k-points' worth of direct transitions —
//! still a sampling, not a Brillouin-zone integral, and its ε₁(0) is graded on a wide bracket
//! for exactly that reason. The instrument's k ≠ 0 machinery (Bloch sums, Δh dispersion,
//! S(k) orthonormality) is unit-tested in `periodic::tests::dielectric_tests`.
//! - ε₂(ω) is a spectrum whose onset sits at the minimum direct gap, ε₁(0) lands in the sane
//!   bracket for a wide-gap insulator, and the rendered reflectance is neutral — diamond is
//!   colourless because nothing in the visible absorbs, which is the trivial-looking statement
//!   the non-trivial gold gate will be measured against.

use helicity_dmath::{fabs, fmax, fmin, sqrt, PI};
use helicity_laws::basis::{read, Basis, BasisSource};
use helicity_laws::contraction::{placement, Function};
use helicity_laws::gaussian::Primitive;
use helicity_laws::nuclear::Licenced;
use helicity_laws::optics::{cie_srgb, index_from_eps, reflectance};
use helicity_laws::periodic::{
    bands_at_points, dielectric_e2, kk_eps1, periodic_scf, Lattice, MonkhorstPack, Site, Split,
};
use std::vec::Vec;

/// CODATA 2018: the picometre and the bohr (the same conversion `basis_offline` uses).
const PM_PER_BOHR: f64 = 52.917_721_054_4;
/// Fine-structure constant inverse, atomic units of velocity of light.
const C_AU: f64 = 137.035_999_177;

/// The offline files, as in `basis_offline`: the caller's own bytes, never redistributable.
struct Files<'a> {
    dataset: &'static str,
    revision: &'static str,
    text: &'a str,
}

impl Licenced for Files<'_> {
    fn redistributable(&self) -> bool {
        false
    }
}

impl BasisSource for Files<'_> {
    fn dataset(&self) -> &'static str {
        self.dataset
    }
    fn revision(&self) -> &'static str {
        self.revision
    }
    fn text(&self) -> &str {
        self.text
    }
}

/// One carbon's worth of STO-3G functions at a centre.
fn carbon_at(centre: [f64; 3], element: &Basis, out: &mut Vec<Function>) {
    let mut room = [Function::new(&[Primitive::s(centre, 1.0)], &[1.0]); 16];
    let count =
        placement(centre, element, &mut room).expect("sixteen functions is room for carbon");
    out.extend_from_slice(&room[..count]);
}

/// ω (hartree) for a wavelength in nm: `ω = 2πc/λ` in atomic units.
fn omega_of_nm(nm: f64) -> f64 {
    let lambda_bohr = nm * 1000.0 / PM_PER_BOHR;
    2.0 * PI * C_AU / lambda_bohr
}

#[test]
#[ignore = "needs the STO-3G carbon file; set HELICITY_BASIS_DIR and pass --ignored"]
fn diamond_is_the_white_gate() {
    let dir = std::env::var("HELICITY_BASIS_DIR").expect("HELICITY_BASIS_DIR is not set");
    let path = format!("{dir}/sto-3g-c.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let source = Files {
        dataset: "pyscf-sto-3g-export",
        revision: "2.15.1",
        text: &text,
    };
    let carbon = read(&source, 6).expect("carbon in the export").basis;

    // Diamond's conventional cubic cell at the room-temperature lattice constant, 356.7 pm:
    // the fcc positions and those shifted by (¼,¼,¼), in fractional coordinates.
    let side = 356.7 / PM_PER_BOHR;
    let lattice = Lattice::cubic(side);
    let frac: [[f64; 3]; 8] = [
        [0.0, 0.0, 0.0],
        [0.0, 0.5, 0.5],
        [0.5, 0.0, 0.5],
        [0.5, 0.5, 0.0],
        [0.25, 0.25, 0.25],
        [0.25, 0.75, 0.75],
        [0.75, 0.25, 0.75],
        [0.75, 0.75, 0.25],
    ];
    // `Site::at` is fractional; the basis `Function`s live at cartesian centres. The two
    // conventions meeting in one array is exactly the bug this comment exists to prevent
    // repeating: the nucleus and its functions must sit on the same point.
    let sites: Vec<Site> = frac
        .iter()
        .map(|f| Site {
            at: *f,
            charge: 6.0,
            ecp: None,
        })
        .collect();
    let mut basis: Vec<Function> = Vec::new();
    for f in frac {
        carbon_at([f[0] * side, f[1] * side, f[2] * side], &carbon, &mut basis);
    }
    assert_eq!(
        basis.len(),
        40,
        "STO-3G carbon is five functions, eight times"
    );

    // One image shell, four harmonics, quadrature order 16: at α = 0.9 and side ≈ 6.74 bohr
    // the truncation errors sit orders of magnitude below the pin's bracket (probe quartets:
    // harmonics 3→5 moves a primitive ERI by ~3e−7 Ha, order 16 against 40 is bit-identical
    // at this α, and the SCF energy's own agreement with the pin below is the end-to-end
    // measurement of whatever remains), and the assembly builds its ERI tensor once — with
    // translational orbits collapsing the symmetry-related quartets of the eight sites — so
    // the gate's cost is two tensor builds.
    let split = Split {
        alpha: 0.9,
        images: 1,
        harmonics: 4,
        order: 16,
    };

    // Eight carbons, forty-eight electrons, twenty-four occupied bands.
    let scf = periodic_scf(&basis, &sites, &lattice, split, 48, 200).expect("diamond SCF");
    println!(
        "diamond conventional cell: E = {:.12} Ha, converged = {}",
        scf.energy, scf.converged
    );
    assert!(scf.converged, "the diamond SCF did not settle");

    // PySCF 2.15.1, pbc KRHF at Γ, density_fit, STO-3G, the same conventional 8-C cell at the
    // same lattice constant: E_cell = −299.329389400 Ha, i.e. −37.416173675 Ha/atom (a 2×2×2
    // conventional mesh on the same cell gives −37.416154309 Ha/atom, 2e−5 away — Γ sampling
    // is not this bracket's problem). The bracket is 5e−3 Ha/atom: density fitting is PySCF's
    // side of the comparison, Ewald truncation this tree's, and both are far below it.
    let pyscf_per_atom = -37.416_173_675;
    let per_atom = scf.energy / 8.0;
    let residue = fabs(per_atom - pyscf_per_atom);
    println!("E/atom {per_atom:.12} Ha against PySCF {pyscf_per_atom:.12}, residue {residue:e}");
    assert!(
        residue < 5e-3,
        "energy residue {residue:e} Ha/atom is past the density-fitting/Ewald bracket"
    );

    // Bands at Γ (v1 sampling; see the header).
    let mesh = MonkhorstPack::new(1, &lattice).expect("mesh order");
    let points = bands_at_points(&basis, &sites, &scf.density, mesh, &lattice, split, 2)
        .expect("band points");
    let occupied = 24;
    let mut vbm = f64::NEG_INFINITY;
    let mut cbm = f64::INFINITY;
    let mut min_direct = f64::INFINITY;
    for point in &points {
        vbm = fmax(vbm, point.energies[occupied - 1]);
        cbm = fmin(cbm, point.energies[occupied]);
        min_direct = fmin(
            min_direct,
            point.energies[occupied] - point.energies[occupied - 1],
        );
    }
    let indirect = cbm - vbm;
    let ev = 27.211_386_245_988;
    println!(
        "gap: indirect {indirect:.4} Ha ({:.2} eV), min direct {min_direct:.4} Ha ({:.2} eV)",
        indirect * ev,
        min_direct * ev
    );
    assert!(
        indirect > 0.0,
        "the valence and conduction bands overlap: {indirect}"
    );
    assert!(
        min_direct > 0.1,
        "min direct gap implausible for HF/STO-3G diamond: {min_direct}"
    );

    // ε₂ on a fine grid, ε₁ by Kramers–Kronig.
    let volume = side * side * side;
    let mut omegas = Vec::new();
    let mut w = 0.0;
    while w <= 0.8001 {
        omegas.push(w);
        w += 0.004;
    }
    let eps2 = dielectric_e2(&points, occupied, volume, &omegas, 0.01);
    assert_eq!(eps2[0], 0.0);
    let onset = omegas
        .iter()
        .zip(eps2.iter())
        .find(|(_, v)| **v > 1e-3)
        .map(|(w, _)| *w);
    println!("ε₂ onset (first ω with ε₂ > 1e−3): {onset:?} Ha against min direct {min_direct:.4}");
    if let Some(start) = onset {
        assert!(
            fabs(start - min_direct) < 0.05,
            "ε₂ rises at {start}, not at the minimum direct gap {min_direct}"
        );
    }
    let eps1_zero = kk_eps1(&omegas, &eps2, &[0.0])[0];
    let n_zero = sqrt(eps1_zero);
    println!("ε₁(0) = {eps1_zero:.4}, n(0) = {n_zero:.4} (measured diamond: 5.7, 2.39; HF/STO-3G undershoots both)");
    assert!(
        eps1_zero > 1.1 && eps1_zero < 9.0,
        "ε₁(0) outside the wide-gap-insulator bracket: {eps1_zero}"
    );

    // Rendered reflectance across the visible must be neutral: diamond absorbs nothing there.
    let mut wavelengths: Vec<f64> = Vec::new();
    let mut target_omegas: Vec<f64> = Vec::new();
    let mut nm = 380.0;
    while nm <= 780.1 {
        wavelengths.push(nm);
        target_omegas.push(omega_of_nm(nm));
        nm += 10.0;
    }
    let eps1_visible = kk_eps1(&omegas, &eps2, &target_omegas);
    let spectrum: Vec<f64> = wavelengths
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let (n, k) = index_from_eps(eps1_visible[i], {
                // ε₂ at the visible ω by the same interpolation the instrument documents.
                let w = target_omegas[i];
                let mut j = 0;
                while j + 1 < omegas.len() && omegas[j + 1] < w {
                    j += 1;
                }
                if j + 1 >= omegas.len() {
                    eps2[omegas.len() - 1]
                } else {
                    let span = omegas[j + 1] - omegas[j];
                    let frac = (w - omegas[j]) / span;
                    eps2[j] * (1.0 - frac) + eps2[j + 1] * frac
                }
            });
            reflectance(n, k)
        })
        .collect();
    let colour = cie_srgb(&wavelengths, &spectrum);
    println!("diamond rendered reflectance spectrum colour (sRGB): {colour:?}");
    let hi = colour.iter().fold(0.0f64, |a, b| fmax(a, *b));
    let lo = colour.iter().fold(1.0f64, |a, b| fmin(a, *b));
    assert!(
        hi - lo < 0.2,
        "diamond renders {colour:?} — not neutral, so something in the visible is absorbing"
    );
}
