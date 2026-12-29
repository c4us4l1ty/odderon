//! B3.24: the self-consistent mesh solve.
//!
//! The gates are written against the two things a loop can fake: settling and converging to the right place. Every
//! reported number is recomputed from the returned density by [`mesh_report`], and the single-point case is compared
//! against [`periodic_scf`] — a different loop on the same assembly — rather than against a stored number, because
//! the split these tests use is deliberately cheap and its energy is not a physical one. What the split has to be is
//! the *same* on both sides, which is what makes the comparison a comparison of loops.

use super::*;
use alloc::vec;

/// A split small enough to run a hundred passes in a test, and identical on both sides of every comparison.
/// Convergence of the lattice sum is B3.16–B3.20's, gated there against published numbers; a gate here that
/// compared one crude split against another would be measuring the wrong thing, so it compares routes instead.
/// The quadrature order is eight rather than forty for the same reason: `ewald_eri_at` rebuilds its Legendre
/// nodes on every call (#338), and a pass is a thousand calls.
pub(super) fn cheap() -> Split {
    Split {
        alpha: 1.0,
        images: 1,
        harmonics: 2,
        order: 8,
    }
}

/// Two `s` shells, one on the nucleus and one displaced. Both on one centre would not do: with every function
/// sharing a centre the exchange's wavevector dependence comes out as a scalar multiplying one fixed matrix, the
/// orbitals cannot turn, and the converged density is the same at every point -- which is exactly what the first
/// version of the variation gate measured, at 1e-6 and below. The displaced centre is what makes the mesh's
/// density per-point rather than repeated.
pub(super) fn pair() -> [Function; 2] {
    [
        Function::new(&[Primitive::s([0.0; 3], 0.8)], &[1.0]),
        Function::new(&[Primitive::s([1.2, 0.0, 0.0], 1.0)], &[1.0]),
    ]
}

/// A ladder of diffuse `s` functions in a small cell: the home overlap's smallest eigenvalue is ~5e-7 of
/// its largest (measured; split-independent, the home overlap being a direct image sum), below the mesh
/// paths' canonical cutoff — the cheap witness that the mesh solves run in a kept subspace. The same cell
/// at the Γ point is `a_near_null_overlap_direction_is_dropped_and_the_loop_still_certifies` in
/// `periodic_scf_tests`.
pub(super) fn diffuse_ladder() -> ([Function; 3], [Site; 1], Lattice, Split) {
    let basis: [Function; 3] = [
        Function::new(&[Primitive::s([0.0; 3], 0.5)], &[1.0]),
        Function::new(&[Primitive::s([0.0; 3], 0.1)], &[1.0]),
        Function::new(&[Primitive::s([0.0; 3], 0.03)], &[1.0]),
    ];
    let sites = [Site {
        at: [0.0; 3],
        charge: 2.0,
        ecp: None,
    }];
    (basis, sites, Lattice::cubic(4.0), cheap())
}

/// The ladder cell's home-overlap spectrum and the count canonical orthogonalisation keeps of it: the
/// precondition every dropped-direction mesh gate below establishes before trusting its own assertions.
pub(super) fn ladder_home_spectrum(
    basis: &[Function],
    sites: &[Site],
    lattice: &Lattice,
    split: Split,
) -> ([f64; 3], usize) {
    use crate::rhf::jacobi;
    let (_one, home_overlap, _charge) = home_one_electron(basis, sites, lattice, split);
    let mut work = home_overlap;
    let mut vectors: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let values = jacobi(&mut work, 3, &mut vectors);
    let (_, kept) = canonical_orthonormaliser(&home_overlap, 3, 1e-6);
    ([values[0], values[1], values[2]], kept)
}

/// **One mesh point is the zone-centre solve.** `order = 1` has a single point at `Γ`, and the mesh loop
/// delegates the fixed-occupation case to `periodic_scf` outright (its plain mixing is not contractive enough
/// on every cell at `Γ`), so this asserts the delegation lands on the same fixed point with the density
/// converted faithfully at the boundary. The energy is asserted non-vacuous first, and the band is printed
/// either way.
#[test]
fn the_single_point_mesh_is_the_zero_wavevector_solve() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let split = cheap();
    let (basis, sites) = cell();
    let mut density = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 1];
    let mesh = MonkhorstPack::new(1, &lattice).unwrap();
    let scf = mesh_scf(&basis, &mut density, &sites, mesh, &lattice, split, 2, 60).unwrap();
    assert!(
        scf.converged,
        "the mesh loop used {} passes and stopped",
        scf.iterations
    );
    let reference = periodic_scf(&basis, &sites, &lattice, split, 2, 60).unwrap();
    assert!(
        reference.converged,
        "the zone-centre loop used {} iterations and stopped",
        reference.iterations
    );
    assert!(
        fabs(scf.energy) > 1e-2,
        "the energy is {:.3e}, too small for the comparison to mean anything",
        scf.energy
    );
    let band = fabs(scf.energy - reference.energy);
    assert!(
        band < 1e-8,
        "the mesh gives {:.15} against the zone-centre solve {:.15} (band {band:.3e})",
        scf.energy,
        reference.energy
    );
    assert!(
        fabs(scf.electrons - 2.0) < 1e-10,
        "the density holds {:.15} electrons",
        scf.electrons
    );
    assert!(
        scf.stationarity < 1e-8,
        "the returned density is {:.3e} from stationary",
        scf.stationarity
    );
    assert_eq!(scf.points, 1);
    assert_eq!(scf.occupied, 1);
}

/// **The eight-point mesh is not the zone centre.** A mesh whose energy equals the `k = 0` energy is a mesh that
/// is not carrying the wavevector: this asserts the difference and prints it, so the next rung can see how much
/// the mesh is worth rather than being told that it is worth something.
#[test]
fn the_eight_point_mesh_is_not_the_zone_centre() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let split = cheap();
    let (basis, sites) = cell();
    let mut one = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 1];
    let gamma = mesh_scf(
        &basis,
        &mut one,
        &sites,
        MonkhorstPack::new(1, &lattice).unwrap(),
        &lattice,
        split,
        2,
        60,
    )
    .unwrap();
    let mut eight = vec![[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 8];
    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    let whole = mesh_scf(&basis, &mut eight, &sites, mesh, &lattice, split, 2, 60).unwrap();
    assert!(gamma.converged && whole.converged, "a loop stopped early");
    let gap = fabs(whole.energy - gamma.energy);
    assert!(
        gap > 1e-6,
        "the mesh {:.15} against the zone centre {:.15} (gap {gap:.3e})",
        whole.energy,
        gamma.energy
    );
    assert!(
        fabs(whole.electrons - 2.0) < 1e-10,
        "the mesh density holds {:.15} electrons",
        whole.electrons
    );
    assert_eq!(whole.points, 8);
}

/// **The converged density is stationary, and the gate builds the number rather than reading it.** The loop's own
/// convergence test looks at the density at the start of the pass that broke; this calls [`mesh_report`] on the
/// returned density, which is the claim a caller would like to trust, and it also checks that the density is not
/// the same matrix at every point — otherwise "self-consistent on a mesh" would mean "self-consistent at Γ, eight
/// times".
#[allow(clippy::needless_range_loop)] // the indices run over the mesh and over matrix positions
#[test]
fn the_converged_density_is_stationary_and_point_dependent() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let split = cheap();
    let basis = pair();
    let sites = [Site {
        at: [0.0; 3],
        charge: 2.0,
        ecp: None,
    }];
    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    let mut density = vec![[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 8];
    let scf = mesh_scf(&basis, &mut density, &sites, mesh, &lattice, split, 2, 80).unwrap();
    assert!(
        scf.converged,
        "the loop used {} passes and stopped",
        scf.iterations
    );
    let reported = mesh_report(&basis, &density, &sites, mesh, &lattice, split).unwrap();
    let residue = fabs(reported.stationarity - scf.stationarity);
    assert!(
        residue < 1e-15,
        "the loop reported {:.3e} and the assembly gives {:.3e}",
        scf.stationarity,
        reported.stationarity
    );
    assert!(
        reported.stationarity < 1e-8,
        "the returned density is {:.3e} from stationary",
        reported.stationarity
    );
    let band = fabs(reported.energy - scf.energy);
    assert!(
        band < 1e-14,
        "the loop reported {:.15} and the assembly gives {:.15}",
        scf.energy,
        reported.energy
    );
    assert!(
        fabs(reported.electrons - 2.0) < 1e-10,
        "the density holds {:.15} electrons",
        reported.electrons
    );
    let mut spread = 0.0;
    for q in 1..mesh.points() {
        for i in 0..2 {
            for j in 0..2 {
                let size = fabs(density[q][i][j].0 - density[0][i][j].0)
                    + fabs(density[q][i][j].1 - density[0][i][j].1);
                if size > spread {
                    spread = size;
                }
            }
        }
    }
    assert!(
        spread > 1e-6,
        "the density differs by {spread:.3e}: one matrix eight times"
    );
}

/// **Four electrons occupy two levels, and the occupation is what makes the density idempotent.** This is the
/// gate for the embedding's doubling meeting the occupation rule: the solve returns every level twice, so the
/// occupied orbitals are columns `0, 2, 4, …` — taking the first `occupied` columns would fill one level twice.
/// The number that catches it is `tr[(DS)²]`, which is `2 N_e = 8` for a two-level closed shell and **16** for one
/// level filled with four electrons. Two helium sites, four electrons, a neutral cell -- and one point, because
/// the question is about the occupation of the embedding's doubled spectrum and not about the mesh, which is
/// eight times the cost for none of the evidence.
#[allow(clippy::needless_range_loop)] // the indices run over the mesh and over matrix positions
#[test]
fn two_sites_occupy_two_levels() {
    let side = 6.0;
    let lattice = Lattice::cubic(side);
    let split = cheap();
    let basis = [
        Function::new(&[Primitive::s([0.0; 3], 0.8)], &[1.0]),
        Function::new(&[Primitive::s([0.5 * side, 0.0, 0.0], 0.8)], &[1.0]),
    ];
    let sites = [
        Site {
            at: [0.0; 3],
            charge: 2.0,
            ecp: None,
        },
        Site {
            at: [0.5, 0.0, 0.0],
            charge: 2.0,
            ecp: None,
        },
    ];
    let mesh = MonkhorstPack::new(1, &lattice).unwrap();
    let mut density = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 1];
    let scf = mesh_scf(&basis, &mut density, &sites, mesh, &lattice, split, 4, 80).unwrap();
    assert!(
        scf.converged,
        "the loop used {} passes and stopped",
        scf.iterations
    );
    assert_eq!(scf.occupied, 2);
    assert!(
        fabs(scf.electrons - 4.0) < 1e-10,
        "the density holds {:.15} electrons against four protons",
        scf.electrons
    );
    assert!(
        scf.stationarity < 1e-8,
        "the returned density is {:.3e} from stationary",
        scf.stationarity
    );
    let (_, home_overlap, _) = home_one_electron(&basis, &sites, &lattice, split);
    let overlap = real_to_complex(&home_overlap, 2);
    let mut idempotency = 0.0;
    for d in 0..mesh.points() {
        let weight = mesh.point(d).unwrap().1;
        let weighted = complex_multiply(&density[d], &overlap, 2);
        let square = complex_multiply(&weighted, &weighted, 2);
        let trace = (0..2).fold(0.0, |acc, i| acc + square[i][i].0);
        idempotency += trace / weight;
    }
    let residue = fabs(idempotency - 8.0);
    assert!(
        residue < 1e-8,
        "tr[(DS)²] is {idempotency:.12} against 8 for two levels: {residue:.3e}"
    );
}

/// **The ceilings that are refusals.** An odd electron count has no closed shell; more occupied orbitals than the
/// basis holds cannot be filled; a density slice that is not one matrix per point describes a cell the mesh does
/// not; and a basis one past the Hermitian embedding's half (the embedding doubles the matrix, so
/// `MAX_FUNCTIONS` / 2 is its ceiling) will not fit. Each is a number the caller gets instead of a
/// matrix of nonsense.
#[test]
fn the_ceilings_are_refusals() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let split = cheap();
    let (basis, sites) = cell();
    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    let mut one = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 1];
    match mesh_scf(&basis, &mut one, &sites, mesh, &lattice, split, 3, 10) {
        Err(EwaldError::Occupation { electrons }) => assert_eq!(electrons, 3),
        other => panic!("three electrons should be refused, got {other:?}"),
    }
    let wide = [
        Function::new(&[Primitive::s([0.0; 3], 0.8)], &[1.0]),
        Function::new(&[Primitive::s([0.0; 3], 1.7)], &[1.0]),
    ];
    match mesh_scf(&wide, &mut one, &sites, mesh, &lattice, split, 6, 10) {
        Err(EwaldError::Occupation { electrons }) => assert_eq!(electrons, 6),
        other => panic!("three orbitals in two shells should be refused: {other:?}"),
    }
    match mesh_scf(&basis, &mut one, &sites, mesh, &lattice, split, 2, 10) {
        Err(EwaldError::Mesh {
            points, density, ..
        }) => {
            assert_eq!(points, 8);
            assert_eq!(density, 1);
        }
        other => panic!("a one-matrix slice for eight points should be refused: {other:?}"),
    }
    let shell = Function::new(&[Primitive::s([0.0; 3], 0.8)], &[1.0]);
    let tall = [shell; MAX_FUNCTIONS / 2 + 1];
    let mut eight = vec![[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 8];
    match mesh_scf(&tall, &mut eight, &sites, mesh, &lattice, split, 2, 10) {
        Err(EwaldError::Complex { shells }) => {
            assert_eq!(shells, MAX_FUNCTIONS / 2 + 1)
        }
        other => panic!("a basis past the embedding's half should be refused, got {other:?}"),
    }
}

/// **The mesh loop converges in the kept subspace, and certifies there.** On the diffuse-ladder cell the
/// home overlap has a sub-cutoff eigenvalue, so every point's solve runs in two of the three functions.
/// At that solution the full-space defect is the coupling to the dropped direction and does not vanish —
/// measured below, recomputed from the returned density — while the reported (projected) stationarity
/// does; that is what lets `converged` fire. The Γ-point analogue is in `periodic_scf_tests`.
#[test]
fn the_mesh_loop_converges_in_the_kept_subspace() {
    let (basis, sites, lattice, split) = diffuse_ladder();
    let (eigenvalues, kept) = ladder_home_spectrum(&basis, &sites, &lattice, split);
    assert!(
        eigenvalues[0] < 1e-6 * eigenvalues[2],
        "smallest eigenvalue {} against largest {}",
        eigenvalues[0],
        eigenvalues[2]
    );
    assert_eq!(kept, 2);

    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    let mut density = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 8];
    let scf = mesh_scf(&basis, &mut density, &sites, mesh, &lattice, split, 2, 80).unwrap();
    assert!(
        scf.converged,
        "the mesh loop used {} passes and stopped",
        scf.iterations
    );
    assert!(
        fabs(scf.electrons - 2.0) < 1e-9,
        "the density holds {} electrons against two",
        scf.electrons
    );
    assert!(
        scf.stationarity < 1e-9,
        "the reported (projected) stationarity is {:.3e}",
        scf.stationarity
    );
    // The energy is the report's at the density that came out, not a number the loop carried along.
    let report = mesh_report(&basis, &density, &sites, mesh, &lattice, split).unwrap();
    assert!(
        fabs(report.energy - scf.energy) < 1e-12,
        "the loop reported {} and the report gives {}",
        scf.energy,
        report.energy
    );
    // The certificate needed projecting: against the full-space defect the same density is not
    // stationary at any point, because it couples to the dropped direction.
    let (one, home_overlap, _charge) = home_one_electron(&basis, &sites, &lattice, split);
    let overlap = real_to_complex(&home_overlap, 3);
    let direct = home_cell_direct(&basis, &density, mesh, &lattice, split).unwrap();
    let gamma = gamma_assembly_for(&basis, &sites, mesh, &lattice, split).unwrap();
    let mut full = 0.0;
    for d in 0..8 {
        let (_wavevector, weight) = mesh.point(d).unwrap();
        let fock = point_fock(
            &basis,
            &density,
            mesh,
            d,
            &lattice,
            split,
            &one,
            &direct,
            gamma.as_ref(),
        )
        .unwrap();
        let local = share_defect(&fock, &density[d], &overlap, 3) / weight;
        if local > full {
            full = local;
        }
    }
    assert!(
        full > 1e-9,
        "the full-space defect is {full:.3e} — the projection is doing work"
    );
}

/// **The smeared loop solves its chemical potential over the kept levels.** Same cell, Fermi–Dirac
/// filling: one chemical potential for the whole mesh, read off the kept spectrum only, with the
/// electron count exact — a levels-count slip (`shells` for `kept`, anywhere along that path) shows up
/// as a wrong count or a non-convergence, not as a plausible number.
#[test]
fn the_smeared_mesh_loop_converges_in_the_kept_subspace() {
    let (basis, sites, lattice, split) = diffuse_ladder();
    let (_eigenvalues, kept) = ladder_home_spectrum(&basis, &sites, &lattice, split);
    assert_eq!(kept, 2);

    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    let mut density = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 8];
    let scf = mesh_scf_smeared(
        &basis,
        &mut density,
        &sites,
        mesh,
        &lattice,
        split,
        2,
        80,
        0.1,
    )
    .unwrap();
    assert!(
        scf.converged,
        "the smeared loop used {} passes and stopped",
        scf.iterations
    );
    assert!(
        fabs(scf.electrons - 2.0) < 1e-9,
        "the density holds {} electrons against two",
        scf.electrons
    );
    assert!(
        scf.stationarity < 1e-9,
        "the reported (projected) stationarity is {:.3e}",
        scf.stationarity
    );
}
