//! B3.23: the Fock spectrum on a mesh, at a fixed density.
//!
//! The interaction of B3.21 is gated; this rung puts the interaction's eigenproblem on the mesh. What it does *not*
//! do is occupy the mesh self-consistently — the density is the closed-shell one and is the same at every point, so
//! these are bands in a fixed operator rather than a converged band structure. The gates below are written so that
//! each of them fails if a piece of that sentence is dropped: the imaginary part has to be there off `k = 0`, the
//! doubling has to hold exactly, and `k = 0` has to return the real solve.

use crate::rhf::{orthonormaliser, solve_generalised};

use super::mesh_scf_tests::{diffuse_ladder, ladder_home_spectrum};
use super::*;

fn split() -> Split {
    Split {
        alpha: 0.9,
        images: 2,
        harmonics: 5,
        order: QUADRATURE_ORDER,
    }
}

/// Two `s` shells, one on the nucleus and one displaced: the displaced centre is what gives the exchange a
/// real-space summand that is not even in the lattice vector, and hence an imaginary part off `k = 0`.
fn basis() -> [Function; 2] {
    [
        Function::new(&[Primitive::s([0.0; 3], 1.1)], &[1.0]),
        Function::new(&[Primitive::s([0.8, 0.0, 0.0], 0.7)], &[1.0]),
    ]
}

/// A real, symmetric, closed-shell density: the fixed density the bands are drawn in.
fn density() -> Matrix {
    let mut density: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    density[0][0] = 0.9;
    density[0][1] = 0.2;
    density[1][0] = 0.2;
    density[1][1] = 0.35;
    density
}

/// **One mesh point is the real solve.** At `order = 1` the only point is `k = 0`, the exchange carries no
/// wavevector, and `mesh_bands` must return the eigenvalues of `periodic_fock`'s matrix under the same metric —
/// each level twice. The comparison is against the assembly B3.20 pinned to published energies, so what it
/// measures is the band path, not the integral.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in three matrices at once
#[test]
fn the_gamma_levels_are_the_real_solution() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = split();
    let basis = basis();
    let sites = sites();
    let density = density();

    let reference = periodic_fock(&basis, &density, &sites, &lattice, split).unwrap();
    let x = orthonormaliser(&reference.overlap, 2);
    let (expected, _) = solve_generalised(&reference.matrix, &x, 2);

    let mesh = MonkhorstPack::new(1, &lattice).unwrap();
    let mut values = [[0.0; MAX_FUNCTIONS]; 1];
    let bands = mesh_bands(&basis, &sites, &density, mesh, &lattice, split, &mut values).unwrap();
    assert_eq!(bands.points, 1);
    assert_eq!(bands.levels, 4);
    let spread = fabs(expected[0] - expected[1]);
    assert!(
        spread > 1e-3,
        "the two levels are {spread:.3e} apart, too close for the comparison to mean anything"
    );
    for level in 0..2 {
        // Each level appears twice; the lower of each pair is the real solve's level.
        let here = values[0][2 * level];
        let residue = fabs(here - expected[level]);
        assert!(
            residue < 1e-9,
            "level {level}: bands {here:+.12}, real solve {:+.12} (residue {residue:.3e})",
            expected[level]
        );
    }
    assert!(
        bands.biggest_imaginary < 1e-14,
        "the imaginary part at k = 0 is {:.3e}, which should be zero",
        bands.biggest_imaginary
    );
}

/// **The imaginary part off `k = 0` is not zero**, and the number says how large it gets: this is what makes a
/// real solve with the imaginary part dropped wrong rather than merely unnecessary. The gate asserts the size so
/// that a change which makes the exchange real again — a lost phase, a transfer passed as zero — fails here
/// instead of quietly turning the band code into the `k = 0` code.
#[test]
fn the_exchange_is_complex_off_gamma() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = split();
    let basis = basis();
    let (one, _, _) = home_one_electron(&basis, &sites(), &lattice, split);
    let density = density();
    let wavevector = [0.37, 0.0, 0.0];
    let (re, im) = fock_at_transfer(&basis, &density, &one, &lattice, split, wavevector).unwrap();
    let mut biggest = 0.0;
    for row in im.iter().take(2) {
        for entry in row.iter().take(2) {
            let size = fabs(*entry);
            if size > biggest {
                biggest = size;
            }
        }
    }
    let real = fabs(re[0][0]) + fabs(re[1][1]);
    assert!(
        real > 1e-2,
        "the real part is {real:.3e}, too small for the imaginary size to be interesting"
    );
    assert!(
        biggest > 1e-4,
        "the imaginary part at k = 0.37 is {biggest:.3e}: the exchange is real, so the bands are \
             not getting off k = 0"
    );
}

/// **Time reversal pairs the bands.** The basis is real and the Fock matrix is Hermitian, so `F(k)` and `F(-k)`
/// have the same spectrum. This is a symmetry of the *whole* assembly — the phases, the transfers and the metric —
/// and it fails if a transfer is dropped, doubled, or passed with the wrong sign.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in three matrices at once
#[test]
fn time_reversal_pairs_the_bands() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = split();
    let basis = basis();
    let sites = sites();
    let density = density();
    let (one, home_overlap, _) = home_one_electron(&basis, &sites, &lattice, split);
    let x = orthonormaliser(&home_overlap, 2);
    let forward = [0.29, 0.13, 0.0];
    let backward = [-0.29, -0.13, 0.0];
    let (re, im) = fock_at_transfer(&basis, &density, &one, &lattice, split, forward).unwrap();
    let (re_back, im_back) =
        fock_at_transfer(&basis, &density, &one, &lattice, split, backward).unwrap();
    let (here, _) = complex_eigen(&re, &im, &x, 2, 2);
    let (there, _) = complex_eigen(&re_back, &im_back, &x, 2, 2);
    let mut worst = 0.0;
    for level in 0..4 {
        let residue = fabs(here[level] - there[level]);
        if residue > worst {
            worst = residue;
        }
    }
    assert!(
        worst < 1e-10,
        "k and -k differ by {worst:.3e} in the levels, so the phases are not pairing"
    );
}

/// **The embedding doubles every level, and the mesh run says so.** `complex_eigen` maps a Hermitian problem onto
/// a real one twice its size, so the spectrum comes back with every level repeated. The gate measures the pairing
/// over a mesh with more than one point rather than trusting the construction.
#[test]
fn the_embedding_doubles_every_level() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = split();
    let basis = basis();
    let sites = sites();
    let density = density();
    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    let points = mesh.points();
    let mut values = [[0.0; MAX_FUNCTIONS]; 8];
    let bands = mesh_bands(
        &basis,
        &sites,
        &density,
        mesh,
        &lattice,
        split,
        &mut values[..points],
    )
    .unwrap();
    // Level 0 and level 2 are two *different* levels: the doubling is only visible if the pair's neighbours are
    // further away than the pair's own gap.
    let spread = fabs(values[0][2] - values[0][0]);
    assert!(
        spread > 1e-4,
        "the levels at the first point are {spread:.3e} apart, too close to see the doubling"
    );
    assert!(
        bands.doubling < 1e-11,
        "a level and its pair differ by {:.3e}: the embedding is not the one written down",
        bands.doubling
    );
    assert!(
        bands.biggest_imaginary > 1e-4,
        "the largest imaginary part over the mesh is {:.3e}: the mesh is not leaving k = 0",
        bands.biggest_imaginary
    );
}

/// **A basis the embedding cannot hold is refused**, and a buffer that cannot hold the mesh is refused: both are
/// ceilings of this rung, and a refusal is how they are stated.
#[test]
fn the_ceilings_are_refusals() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = split();
    let sites = sites();
    let density = density();
    let shell = Function::new(&[Primitive::s([0.0; 3], 1.1)], &[1.0]);
    let wide = [shell; MAX_FUNCTIONS / 2 + 1];
    let mut values = [[0.0; MAX_FUNCTIONS]; 8];
    let mesh = MonkhorstPack::new(1, &lattice).unwrap();
    match mesh_bands(&wide, &sites, &density, mesh, &lattice, split, &mut values) {
        Err(EwaldError::Complex { shells }) => {
            assert_eq!(shells, MAX_FUNCTIONS / 2 + 1)
        }
        other => panic!("a basis past the embedding's half should be refused, got {other:?}"),
    }
    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    let basis = basis();
    let mut one = [[0.0; MAX_FUNCTIONS]; 1];
    match mesh_bands(&basis, &sites, &density, mesh, &lattice, split, &mut one) {
        Err(EwaldError::Levels { points, slots }) => {
            assert_eq!(points, 8);
            assert_eq!(slots, 1);
        }
        other => {
            panic!("a one-point buffer for an eight-point mesh should be refused: {other:?}")
        }
    }
}

/// **Bands from a near-null home overlap are the kept subspace's bands.** On the diffuse-ladder cell the
/// home overlap has one eigenvalue below the canonical cutoff, so every point produces `2·kept` levels —
/// each still doubled, which is asserted to the same tolerance as the full-space case — and the entries
/// past them are untouched zeros. Before canonical orthogonalisation this cell's spectrum was available
/// only at the mercy of a Cholesky pivot.
#[test]
fn bands_on_a_near_null_home_overlap_come_from_the_kept_subspace() {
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
    let density: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut values = [[0.0; MAX_FUNCTIONS]; 8];
    let bands = mesh_bands(&basis, &sites, &density, mesh, &lattice, split, &mut values)
        .expect("a valid cell");
    assert_eq!(bands.points, 8);
    assert_eq!(bands.levels, 2 * kept);
    assert!(
        bands.doubling < 1e-11,
        "the doubling is {:.3e} wide",
        bands.doubling
    );
    for point in values.iter() {
        for level in 0..2 * kept {
            assert!(point[level].is_finite(), "a non-finite level");
            if level > 0 {
                assert!(
                    point[level] >= point[level - 1],
                    "levels not ascending: {} after {}",
                    point[level],
                    point[level - 1]
                );
            }
        }
        for level in point[2 * kept..].iter() {
            assert_eq!(*level, 0.0, "an unwritten level was touched");
        }
    }
}
