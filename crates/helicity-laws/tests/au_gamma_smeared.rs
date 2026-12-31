//! Gold-gate rung 2, first step (B3.50): primitive Au at the one-point (Γ) mesh under Fermi–Dirac
//! smearing — nineteen valence electrons, an odd count no closed shell can hold. The fixed occupation
//! refuses it outright; the smeared solve fills fractionally to one chemical potential for the mesh.
//! Plain mixing did not converge this cell in two hundred passes (energy still drifting at
//! −135.631 Ha, stationarity 1.6e-4); with Pulay DIIS in the mesh loop it converges in fourteen, and
//! the reported stationarity is `mesh_report`'s recomputation on the returned density, not the
//! loop's own bookkeeping.
//!
//! The energy is a regression pin on this engine's Γ assembly, not a cross-code oracle, and the
//! cross-code comparison it once deferred is now settled (2026-12-26): PySCF's Γ-only GDF under a
//! hand-rolled smearing loop gives −135.157170042298 Ha at σ = 0.01 with a cleanly half-filled top
//! level, but that loop diagonalised its Fock matrix against `get_ovlp`'s overlap — PySCF 2.7.0's
//! screened lattice sums, whose diffuse-s Bloch norm is 1.94 against the converged 12.739 (analytic
//! lattice sum; this engine's `lattice_overlap` reproduces it, and the diffuse-p α = 0.054 triplet's
//! near-cancelling 1e-5, to four decimals). The PySCF density therefore holds 23.57 electrons in the
//! converged metric and is 11 Ha from stationary there: it is the fixed point of a truncated-metric
//! model, not a Bloch Γ density, and the 0.401 Ha gap is that truncation, not two SCF basins. This
//! engine gives −135.558022391342 Ha with the top two levels at f = 0.75/0.25 (ζ = 0.25, entropy
//! 2.24934060) — the converged Bloch Γ energy, from the assembly gated against the Ewald kernel walk
//! to <1e-9 (B3.48) and against PySCF's FFTDF on Au+H to 5e-6 Ha (`au_h_fock`). The pin certifies the
//! fixed point, its stationarity and its occupation structure, which is what rung 2 needs from Γ.

use helicity_laws::basis::basis_cartesian;
use helicity_laws::contraction::{placement, Function};
use helicity_laws::ecp::AU_DEF2;
use helicity_laws::gaussian::Primitive;
use helicity_laws::periodic::{mesh_scf_smeared, Lattice, MonkhorstPack, Site, Split};
use helicity_laws::rhf::MAX_FUNCTIONS;

const HALF_EDGE: f64 = 3.853_151_568_111_945_5;

#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "slow gate: the Γ assembly and Ewald one-electron sums at 37 gold shells"
)]
fn the_gamma_smeared_gold_solve_converges() {
    let lattice = Lattice::new([
        [0.0, HALF_EDGE, HALF_EDGE],
        [HALF_EDGE, 0.0, HALF_EDGE],
        [HALF_EDGE, HALF_EDGE, 0.0],
    ])
    .expect("a primitive fcc cell");
    let text = include_str!("fixtures/au-def2-svp.json");
    let au = basis_cartesian(text, 79).expect("gold is in the fixture");
    assert_eq!(au.functions(), 37, "def2-SVP gold, Cartesian");
    let placeholder = Function::new(&[Primitive::s([0.0; 3], 1.0)], &[1.0]);
    let mut basis = vec![placeholder; 37];
    let written = placement([0.0; 3], &au, &mut basis).expect("room");
    assert_eq!(written, 37);
    let sites = [Site {
        at: [0.0; 3],
        charge: 19.0,
        ecp: Some(AU_DEF2),
    }];
    let split = Split {
        alpha: 0.6,
        images: 1,
        harmonics: 8,
        order: 12,
    };
    let mesh = MonkhorstPack::new(1, &lattice).unwrap();
    let mut density = vec![[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 1];
    let solved = mesh_scf_smeared(
        &basis,
        &mut density,
        &sites,
        mesh,
        &lattice,
        split,
        19,
        200,
        0.01,
    )
    .expect("the smeared solve admits nineteen electrons");
    assert!(
        solved.converged,
        "DIIS converges where plain mixing stalled: {} passes, stationarity {:e}",
        solved.iterations, solved.stationarity
    );
    // The remaining tolerances are structural, not bit-exact: a DIIS trajectory is amplified FP noise
    // across compilers (1.83 on CI against 1.85 here), so the pins certify the fixed point's shape —
    // count, stationarity, occupation pattern, iteration class — with orders of magnitude to spare,
    // while `converged` above stays strict. Fourteen passes measured locally; 150 still separates
    // convergence from the plain-mixing stall at the 200 cap.
    assert!(
        solved.iterations <= 150,
        "DIIS converges in fourteen passes here; the stall it replaced never converged: {}",
        solved.iterations
    );
    assert!(
        (solved.electrons - 19.0).abs() < 1e-9,
        "the smeared filling holds the count: {}",
        solved.electrons
    );
    assert!(
        (solved.energy - (-135.558022391342)).abs() < 1e-6,
        "Γ energy pin: {}",
        solved.energy
    );
    assert!(
        solved.stationarity < 1e-6,
        "mesh_report's recomputed stationarity: {:e}",
        solved.stationarity
    );
    assert!(
        (solved.fractional - 0.25).abs() < 1e-4,
        "the top two levels sit at f = 0.75/0.25: ζ = {}",
        solved.fractional
    );
}
