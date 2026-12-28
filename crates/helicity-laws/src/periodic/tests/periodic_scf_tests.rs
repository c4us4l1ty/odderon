use super::periodic_fock_tests::split;
use super::*;

/// A helium nucleus in a box with two `s` functions on it: the smallest cell in which the loop has anything to do,
/// since one function's density is fixed by the electron count and the Solve is a division.
fn helium(second: f64) -> ([Function; 2], [Site; 1]) {
    let basis = [
        Function::new(&[Primitive::s([0.0; 3], 2.0)], &[1.0]),
        Function::new(&[Primitive::s([0.0; 3], second)], &[1.0]),
    ];
    (
        basis,
        [Site {
            at: [0.0; 3],
            charge: 2.0,
            ecp: None,
        }],
    )
}

/// The cell's energy at an arbitrary density — the same assembly the loop calls, not a second implementation.
fn energy_at(basis: &[Function], sites: &[Site], side: f64, density: &Matrix) -> f64 {
    periodic_fock(
        basis,
        density,
        sites,
        &Lattice::cubic(side),
        split(side, 1.4, 4.0),
    )
    .expect("a positive side and split")
    .total
}

/// **The loop lands on a fixed point, and the fixed point is what it reports.** Convergence inside
/// [`periodic_scf`] is its own condition; this recomputes both numbers from the matrices that came out, so a loop
/// that broke on a stale matrix would pass its own check and fail here.
#[test]
fn the_loop_reaches_a_stationary_point() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let (basis, sites) = helium(0.8);
    let scf = periodic_scf(&basis, &sites, &lattice, split(side, 1.4, 4.0), 2, 60)
        .expect("a positive side and split");
    assert!(
        scf.converged,
        "the loop used {} iterations and stopped",
        scf.iterations
    );
    assert!(
        stationarity(&scf.matrix, &scf.density, &scf.overlap, 2) < 1e-9,
        "the reported matrix is {:.3e} from stationary",
        stationarity(&scf.matrix, &scf.density, &scf.overlap, 2)
    );
    assert!(
        scf.idempotency < 1e-10,
        "the density is {:.3e} from idempotent",
        scf.idempotency
    );
    assert!(
        fabs(scf.electrons - 2.0) < 1e-12,
        "the density holds {:.15} electrons against two protons",
        scf.electrons
    );
    assert_eq!(scf.occupied, 1);
    // The energy is the assembly's at the density that came out, not a number the loop carried along.
    let recomputed = periodic_fock(
        &basis,
        &scf.density,
        &sites,
        &lattice,
        split(side, 1.4, 4.0),
    )
    .expect("a positive side and split")
    .total;
    assert!(
        fabs(recomputed - scf.energy) < 1e-12,
        "the loop reported {:.15} and the assembly gives {:.15}",
        scf.energy,
        recomputed
    );
}

/// **A fixed point does not depend on where the iteration started.** Three guesses — the zero density, a scaled
/// identity and a deliberately lopsided one — must reach the same energy, because a self-consistent solution is a
/// property of the cell and not of the path to it.
#[test]
fn the_answer_does_not_depend_on_the_guess() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let (basis, sites) = helium(0.8);
    let zero: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut scaled = zero;
    scaled[0][0] = 1.0;
    scaled[1][1] = 1.0;
    let mut lopsided = zero;
    lopsided[0][0] = 1.9;
    lopsided[1][1] = 0.1;
    lopsided[0][1] = 0.4;
    lopsided[1][0] = 0.4;
    let mut energies = [0.0f64; 3];
    for (index, guess) in [zero, scaled, lopsided].iter().enumerate() {
        let scf = periodic_scf_from(
            &basis,
            &sites,
            &lattice,
            split(side, 1.4, 4.0),
            2,
            60,
            guess,
        )
        .expect("a positive side and split");
        assert!(scf.converged, "guess {} did not converge", index);
        energies[index] = scf.energy;
    }
    for other in energies.iter().skip(1) {
        assert!(
            fabs(other - energies[0]) < 1e-10 * fabs(energies[0]),
            "the guesses reach {:.15} and {:.15}",
            energies[0],
            other
        );
    }
}

/// **The energy is stationary along the direction Brillouin's theorem names, and only along that one.** A
/// converged RHF energy has no first-order term under a *rotation between orbitals* — that is the theorem — and
/// it emphatically does have one under a general symmetric change of density, which is what this test first got
/// wrong: the unconstrained gradient is `F`, and only its projection onto the tangent space of the density
/// manifold vanishes. So the perturbation rotates the occupied orbital into the virtual one, the derivative is a
/// centred difference, and the control is a finite rotation that the energy must feel.
#[test]
fn the_energy_is_stationary_in_the_density() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let (basis, sites) = helium(0.8);
    let scf = periodic_scf(&basis, &sites, &lattice, split(side, 1.4, 4.0), 2, 60)
        .expect("a positive side and split");
    // `D(t) = 2 c cᵀ` with `c = (c₁ + t c₂)/√(1 + t²)`: a rotation in the `S` metric, so `cᵀ S c = 1` and
    // `tr[D S] = 2` for every `t`. Written without a trigonometric function because this crate is `no_std` and
    // the parametrisation only has to be smooth and to have a non-zero `dt/dθ` at the fixed point.
    let turned = |t: f64| {
        let mut density: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        let norm = sqrt(1.0 + t * t);
        let first = (scf.vectors[0][0] + t * scf.vectors[0][1]) / norm;
        let second = (scf.vectors[1][0] + t * scf.vectors[1][1]) / norm;
        density[0][0] = 2.0 * first * first;
        density[0][1] = 2.0 * first * second;
        density[1][0] = 2.0 * first * second;
        density[1][1] = 2.0 * second * second;
        energy_at(&basis, &sites, side, &density)
    };
    let epsilon = 1e-4;
    let gradient = |t: f64| (turned(t + epsilon) - turned(t - epsilon)) / (2.0 * epsilon);
    let stationary = fabs(gradient(0.0));
    assert!(
        stationary < 1e-6,
        "the converged energy still has a first-order term: {:.3e}",
        stationary
    );
    // A finite rotation, which the energy must feel: without this the gate above would also pass for a curve
    // that is flat everywhere, which is a much stronger claim than stationarity.
    let bent = fabs(turned(0.05) - turned(0.0));
    assert!(
        bent > 1e-6,
        "the energy does not respond to a rotation at all: {:.3e}",
        bent
    );
}

/// **The converged energy does not care where the split is.** B3.17 gated one Fock matrix; this gates the solve
/// that consumed it, which is the only way to know the `α`-freedom survived a fixed point rather than a single
/// evaluation. Each split carries its own derived cutoffs.
#[test]
fn the_converged_energy_is_alpha_free() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let (basis, sites) = helium(0.8);
    let mut lowest = f64::INFINITY;
    let mut highest = f64::NEG_INFINITY;
    for alpha in [1.0, 2.2] {
        let scf = periodic_scf(&basis, &sites, &lattice, split(side, alpha, 4.0), 2, 60)
            .expect("a positive side and split");
        assert!(scf.converged, "α = {} did not converge", alpha);
        if scf.energy < lowest {
            lowest = scf.energy;
        }
        if scf.energy > highest {
            highest = scf.energy;
        }
    }
    assert!(
        highest - lowest < 1e-9,
        "the converged energy moves by {:.3e} between splits",
        highest - lowest
    );
}

/// **A bigger basis is a lower energy, in the same cell.** The variational principle is the one statement a
/// `k = 0` solution still makes exactly, and it is the only gate here that compares two *different* calculations
/// rather than two routes to the same one.
#[test]
fn more_functions_lower_the_energy() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let sites = [Site {
        at: [0.0; 3],
        charge: 2.0,
        ecp: None,
    }];
    let one = [Function::new(&[Primitive::s([0.0; 3], 1.6)], &[1.0])];
    let single = periodic_scf(&one, &sites, &lattice, split(side, 1.4, 4.0), 2, 60)
        .expect("a positive side and split");
    // The second basis contains the first, which is what makes the comparison a statement about the variational
    // principle rather than about two unrelated exponents.
    let pair = [
        Function::new(&[Primitive::s([0.0; 3], 1.6)], &[1.0]),
        Function::new(&[Primitive::s([0.0; 3], 0.7)], &[1.0]),
    ];
    let doubled = periodic_scf(&pair, &sites, &lattice, split(side, 1.4, 4.0), 2, 60)
        .expect("a positive side and split");
    assert!(
        doubled.energy < single.energy - 1e-6,
        "two functions give {:.12} against one function's {:.12}",
        doubled.energy,
        single.energy
    );
}

/// **An occupation no closed-shell density can hold is refused**, rather than filled from the bottom up and
/// reported as if it were the answer.
#[test]
fn an_impossible_occupation_is_refused() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let (basis, sites) = helium(0.8);
    let split = split(side, 1.4, 4.0);
    for electrons in [1, 5] {
        match periodic_scf(&basis, &sites, &lattice, split, electrons, 20) {
            Err(EwaldError::Occupation { electrons: asked }) => assert_eq!(asked, electrons),
            Err(other) => panic!("{} electrons were refused as {:?}", electrons, other),
            Ok(_) => panic!("{} electrons in two functions were accepted", electrons),
        }
    }
}

/// **A near-null overlap direction is dropped, and the loop still certifies its solution.** A ladder of
/// diffuse `s` functions in a small cell at one image shell: the truncated Bloch overlap's smallest
/// eigenvalue is ~5e-7 of its largest, below the Γ loop's canonical cutoff, so the solve runs in a
/// two-dimensional subspace of the three-function basis. At that subspace solution the *full-space*
/// residual is the coupling to the dropped direction and does not vanish; the reported stationarity is
/// the projected one, which does — that is what lets `converged` fire at all. (The Au+H cell is the same
/// phenomenon at 42 functions, an hour per look; this is the cheap witness.)
#[test]
fn a_near_null_overlap_direction_is_dropped_and_the_loop_still_certifies() {
    use crate::rhf::jacobi;

    let side = 4.0;
    let lattice = Lattice::cubic(side);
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
    let split = Split {
        alpha: 0.6,
        images: 1,
        harmonics: 8,
        order: 12,
    };

    // The precondition, established on the same overlap the loop orthogonalises: one direction below the
    // cutoff, two kept.
    let zero: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let screened = periodic_fock(&basis, &zero, &sites, &lattice, split).expect("a valid cell");
    let mut work = screened.overlap;
    let mut eigvecs: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let values = jacobi(&mut work, 3, &mut eigvecs);
    assert!(
        values[0] < 1e-6 * values[2],
        "smallest eigenvalue {} against largest {}",
        values[0],
        values[2]
    );
    let (_, kept) = canonical_orthonormaliser(&screened.overlap, 3, 1e-6);
    assert_eq!(kept, 2);

    let scf = periodic_scf(&basis, &sites, &lattice, split, 2, 80).expect("a valid cell");
    assert!(
        scf.converged,
        "the loop used {} iterations and stopped",
        scf.iterations
    );
    assert_eq!(scf.occupied, 1);
    assert!(
        fabs(scf.electrons - 2.0) < 1e-12,
        "the density holds {} electrons against two protons",
        scf.electrons
    );
    assert!(
        scf.idempotency < 1e-12,
        "the density is {:.3e} from idempotent",
        scf.idempotency
    );
    assert!(
        scf.stationarity < 1e-9,
        "the reported (projected) stationarity is {:.3e}",
        scf.stationarity
    );
    // The certificate needed projecting: against the full-space residual the same solution is not
    // stationary, because it couples to the dropped direction.
    let full = stationarity(&scf.matrix, &scf.density, &scf.overlap, 3);
    assert!(
        full > 1e-9,
        "the full-space residual is {full:.3e} — the projection is doing work"
    );
    // Only the kept subspace has eigenvalues; the dropped column is exactly zero.
    let nonzero = scf.eigenvalues[..3].iter().filter(|&&e| e != 0.0).count();
    assert_eq!(nonzero, kept);
    // And the energy is the assembly's at the density that came out.
    let recomputed =
        periodic_fock(&basis, &scf.density, &sites, &lattice, split).expect("a valid cell");
    assert!(
        fabs(recomputed.total - scf.energy) < 1e-12,
        "the loop reported {} and the assembly gives {}",
        scf.energy,
        recomputed.total
    );
}
