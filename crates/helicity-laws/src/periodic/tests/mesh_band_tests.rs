//! B3.23: the Fock spectrum on a mesh, at a fixed density.
//!
//! The interaction of B3.21 is gated; this rung puts the interaction's eigenproblem on the mesh. What it does *not*
//! do is occupy the mesh self-consistently — the density is the closed-shell one and is the same at every point, so
//! these are bands in a fixed operator rather than a converged band structure. The gates below are written so that
//! each of them fails if a piece of that sentence is dropped: the imaginary part has to be there off `k = 0`,
//! the levels have to be the distinct spectrum (the Hermitian solve returns each once), and `k = 0` has to
//! return the real solve.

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
    assert_eq!(bands.levels, 2);
    let spread = fabs(expected[0] - expected[1]);
    assert!(
        spread > 1e-3,
        "the two levels are {spread:.3e} apart, too close for the comparison to mean anything"
    );
    for level in 0..2 {
        let here = values[0][level];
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
    let (here, _) = hermitian_eigen(&re, &im, &x, 2, 2);
    let (there, _) = hermitian_eigen(&re_back, &im_back, &x, 2, 2);
    let mut worst = 0.0;
    for level in 0..2 {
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

/// **The levels are the distinct spectrum, once each.** The Hermitian solve diagonalises in the kept
/// subspace directly, so a mesh point returns its `kept` levels without the repetition the old real
/// embedding imposed — the gate pins the count and the separation that makes a repeated level visible
/// if one ever creeps back, over a mesh with more than one point.
#[test]
fn the_levels_are_the_distinct_spectrum() {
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
    assert_eq!(bands.levels, 2);
    // The two levels are two *different* levels, further apart than any repetition would sit.
    let spread = fabs(values[0][1] - values[0][0]);
    assert!(
        spread > 1e-4,
        "the levels at the first point are {spread:.3e} apart, too close to tell a repetition from a level"
    );
    assert!(
        bands.biggest_imaginary > 1e-4,
        "the largest imaginary part over the mesh is {:.3e}: the mesh is not leaving k = 0",
        bands.biggest_imaginary
    );
}

/// **A basis past the fixed width is refused**, and a buffer that cannot hold the mesh is refused: both are
/// ceilings of this rung, and a refusal is how they are stated. (The thirty-three-shell embedding cap this
/// test used to pin is gone with the embedding: `mesh_bands` diagonalises in the kept subspace, which fits
/// the fixed width at any shell count the width itself allows.)
#[test]
fn the_ceilings_are_refusals() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = split();
    let sites = sites();
    let density = density();
    let shell = Function::new(&[Primitive::s([0.0; 3], 1.1)], &[1.0]);
    let wide = [shell; MAX_FUNCTIONS + 1];
    let mut values = [[0.0; MAX_FUNCTIONS]; 8];
    let mesh = MonkhorstPack::new(1, &lattice).unwrap();
    match mesh_bands(&wide, &sites, &density, mesh, &lattice, split, &mut values) {
        Err(EwaldError::Basis { shells }) => assert_eq!(shells, MAX_FUNCTIONS + 1),
        other => panic!("a basis past the fixed width should be refused, got {other:?}"),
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
/// home overlap has one eigenvalue below the canonical cutoff, so every point produces `kept` levels and
/// the entries past them are untouched zeros. Before canonical orthogonalisation this cell's spectrum was
/// available only at the mercy of a Cholesky pivot.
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
    assert_eq!(bands.levels, kept);
    for point in values.iter() {
        for level in 0..kept {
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
        for level in point[kept..].iter() {
            assert_eq!(*level, 0.0, "an unwritten level was touched");
        }
    }
}

/// The transfer Fock built the slow way: every quartet through [`home_cell_pair_kernel`], direct and exchange
/// alike — the arithmetic `fock_at_transfer` used before the Poisson factorisation, kept here as its oracle.
#[allow(clippy::needless_range_loop)] // four matrix indices in the Coulomb contraction
fn manual_kernel_fock(
    basis: &[Function],
    density: &Matrix,
    one: &Matrix,
    lattice: &Lattice,
    split: Split,
    transfer: [f64; 3],
) -> (Matrix, Matrix) {
    let n = basis.len();
    let mut re = *one;
    let mut im = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            for l in 0..n {
                for m in 0..n {
                    let weight = density[l][m];
                    if weight == 0.0 {
                        continue;
                    }
                    let direct = home_cell_pair_kernel(
                        &basis[i], &basis[j], &basis[l], &basis[m], lattice, split, [0.0; 3],
                    )
                    .unwrap();
                    re[i][j] += weight * direct.total().0;
                    let exchange = home_cell_pair_kernel(
                        &basis[i], &basis[l], &basis[j], &basis[m], lattice, split, transfer,
                    )
                    .unwrap();
                    re[i][j] -= 0.5 * weight * exchange.total().0;
                    im[i][j] -= 0.5 * weight * exchange.total().1;
                }
            }
        }
    }
    (re, im)
}

/// **The Poisson contraction is the kernel's.** The mesh assembly reaches the B3.21 kernel's numbers by a
/// different summation — home pair transforms on a shifted reciprocal grid, no screened images, no damping,
/// no background term — so the gate contracts the same density both ways, quartet by quartet through the
/// kernel and point by point through [`fock_at_transfer`], at zero transfer and off it, on the toy cell and
/// on the diffuse ladder (whose α = 0.03 shell is where both truncations are loosest). Agreement to the
/// worse of the two truncations is the statement that the factorisation changed the cost and not the operator.
#[allow(clippy::needless_range_loop)] // four matrix indices in the Coulomb contraction
#[test]
fn the_poisson_sum_is_the_kernel() {
    let worst_of = |basis: &[Function],
                    density: &Matrix,
                    one: &Matrix,
                    lattice: &Lattice,
                    split: Split,
                    oracle_split: Split,
                    transfers: &[[f64; 3]]|
     -> f64 {
        let n = basis.len();
        let mut worst = 0.0f64;
        for &transfer in transfers {
            let (re, im) = fock_at_transfer(basis, density, one, lattice, split, transfer).unwrap();
            let (expect_re, expect_im) =
                manual_kernel_fock(basis, density, one, lattice, oracle_split, transfer);
            for i in 0..n {
                for j in 0..n {
                    worst = fmax(worst, fabs(re[i][j] - expect_re[i][j]));
                    worst = fmax(worst, fabs(im[i][j] - expect_im[i][j]));
                }
            }
        }
        worst
    };
    let lattice = Lattice::cubic(4.0);
    let split = split();
    let toy = basis();
    let (one, _, _) = home_one_electron(&toy, &sites(), &lattice, split);
    let toy_worst = worst_of(
        &toy,
        &density(),
        &one,
        &lattice,
        split,
        split,
        &[[0.0; 3], [0.29, 0.13, 0.0], [-0.41, 0.07, 0.23]],
    );
    let (ladder_basis, ladder_sites, ladder_lattice, ladder_split) = diffuse_ladder();
    let (ladder_one, _, _) =
        home_one_electron(&ladder_basis, &ladder_sites, &ladder_lattice, ladder_split);
    let mut ladder_density: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..3 {
        for j in 0..3 {
            ladder_density[i][j] = 0.4 / (1.0 + fabs(i as f64 - j as f64));
        }
    }
    // The ladder's own split is `cheap()` — harmonics 2, images 1 — at which the kernel itself sits 1.7e-2
    // from converged on the α = 0.03 shell, so the oracle runs at a boosted split while the Poisson side
    // keeps `cheap()`: the identity being gated is between the two summations at convergence, and the
    // Poisson side's indifference to the cutoffs is part of what is being shown.
    let ladder_oracle = Split {
        alpha: ladder_split.alpha,
        images: 6,
        harmonics: 16,
        order: 80,
    };
    let ladder_worst = worst_of(
        &ladder_basis,
        &ladder_density,
        &ladder_one,
        &ladder_lattice,
        ladder_split,
        ladder_oracle,
        &[[0.0; 3], [0.31, -0.17, 0.11]],
    );
    assert!(
        toy_worst < 1e-11 && ladder_worst < 1e-9,
        "poisson vs kernel: toy worst {toy_worst:.3e}, ladder worst {ladder_worst:.3e}"
    );
}

/// **The Hermitian solve is the embedding's, without the doubling.** [`hermitian_eigen`] diagonalises in
/// the kept subspace directly where the old solver embedded into a twice-wide real problem; the oracle
/// here rebuilds that embedding in the test and solves it with the subspace solver, so the distinct
/// spectrum is compared against the arithmetic it replaced — on the toy cell at full kept count and on
/// the ladder in a proper subspace (`kept < shells`). The returned coefficients are held to the equation
/// itself: `F c = ε S c` and `C† S C = 1`, which is what `mesh_solve` builds densities from.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in three matrices at once
#[test]
fn the_hermitian_solve_is_the_embedding() {
    use crate::rhf::solve_generalised_subspace;
    // The retired solver, rebuilt as an oracle: embed, solve the subspace problem, keep the even levels.
    let oracle_levels = |re: &Matrix,
                         im: &Matrix,
                         x: &Matrix,
                         shells: usize,
                         kept: usize|
     -> [f64; MAX_FUNCTIONS] {
        let wide = 2 * shells;
        let mut fock = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        let mut metric = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        for i in 0..shells {
            for j in 0..shells {
                fock[i][j] = re[i][j];
                fock[i][j + shells] = -im[i][j];
                fock[i + shells][j] = im[i][j];
                fock[i + shells][j + shells] = re[i][j];
            }
            for j in 0..kept {
                metric[i][j] = x[i][j];
                metric[i + shells][kept + j] = x[i][j];
            }
        }
        let (values, _) = solve_generalised_subspace(&fock, &metric, wide, 2 * kept);
        let mut distinct = [0.0; MAX_FUNCTIONS];
        for o in 0..kept {
            distinct[o] = values[2 * o];
        }
        distinct
    };
    let check_case = |basis: &[Function],
                      density: &Matrix,
                      sites: &[Site],
                      lattice: &Lattice,
                      split: Split,
                      transfer: [f64; 3],
                      canonical: bool|
     -> (f64, f64, f64) {
        let shells = basis.len();
        let (one, overlap, _) = home_one_electron(basis, sites, lattice, split);
        let (x, kept) = if canonical {
            canonical_orthonormaliser(&overlap, shells, CANONICAL_TOL)
        } else {
            (orthonormaliser(&overlap, shells), shells)
        };
        let (re, im) = fock_at_transfer(basis, density, &one, lattice, split, transfer).unwrap();
        let (values, coefficients) = hermitian_eigen(&re, &im, &x, shells, kept);
        let oracle = oracle_levels(&re, &im, &x, shells, kept);
        let mut worst_level = 0.0f64;
        for o in 0..kept {
            worst_level = fmax(worst_level, fabs(values[o] - oracle[o]));
        }
        // The Ritz residual `Xᵀ(F c - ε S c)` — the component inside the kept subspace, which is the
        // part the diagonalisation controls (outside it, a subspace pair's residual is the projection
        // the canonicalisation chose, not an error) — and orthonormality `C† S C = 1`, in the shell basis.
        let mut worst_residual = 0.0f64;
        let mut worst_orthonormal = 0.0f64;
        for o in 0..kept {
            let mut norm = 0.0f64;
            for a in 0..kept {
                let (mut fr, mut fi) = (0.0f64, 0.0f64);
                for i in 0..shells {
                    let (mut gr, mut gi) = (0.0f64, 0.0f64);
                    for j in 0..shells {
                        let (cr, ci) = coefficients[j][o];
                        gr += re[i][j] * cr - im[i][j] * ci;
                        gi += re[i][j] * ci + im[i][j] * cr;
                    }
                    let mut sr = 0.0f64;
                    let mut si = 0.0f64;
                    for j in 0..shells {
                        sr += overlap[i][j] * coefficients[j][o].0;
                        si += overlap[i][j] * coefficients[j][o].1;
                    }
                    fr += x[i][a] * (gr - values[o] * sr);
                    fi += x[i][a] * (gi - values[o] * si);
                }
                norm += fr * fr + fi * fi;
            }
            worst_residual = fmax(worst_residual, sqrt(norm));
            for p in 0..kept {
                let (mut gr, mut gi) = (0.0f64, 0.0f64);
                for i in 0..shells {
                    let mut scr = 0.0f64;
                    let mut sci = 0.0f64;
                    for j in 0..shells {
                        scr += overlap[i][j] * coefficients[j][p].0;
                        sci += overlap[i][j] * coefficients[j][p].1;
                    }
                    gr += coefficients[i][o].0 * scr + coefficients[i][o].1 * sci;
                    gi += coefficients[i][o].0 * sci - coefficients[i][o].1 * scr;
                }
                let want_re = if o == p { 1.0 } else { 0.0 };
                worst_orthonormal = fmax(worst_orthonormal, fabs(gr - want_re));
                worst_orthonormal = fmax(worst_orthonormal, fabs(gi));
            }
        }
        (worst_level, worst_residual, worst_orthonormal)
    };
    let lattice = Lattice::cubic(4.0);
    let split = split();
    let toy = basis();
    let (toy_level, toy_residual, toy_orthonormal) = check_case(
        &toy,
        &density(),
        &sites(),
        &lattice,
        split,
        [0.29, 0.13, 0.0],
        false,
    );
    let (ladder_basis, ladder_sites, ladder_lattice, ladder_split) = diffuse_ladder();
    let mut ladder_density: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..3 {
        for j in 0..3 {
            ladder_density[i][j] = 0.4 / (1.0 + fabs(i as f64 - j as f64));
        }
    }
    let (ladder_level, ladder_residual, ladder_orthonormal) = check_case(
        &ladder_basis,
        &ladder_density,
        &ladder_sites,
        &ladder_lattice,
        ladder_split,
        [0.31, -0.17, 0.11],
        true,
    );
    assert!(
        toy_level < 1e-10
            && ladder_level < 1e-9
            && toy_residual < 1e-10
            && ladder_residual < 1e-9
            && toy_orthonormal < 1e-10
            && ladder_orthonormal < 1e-9,
        "levels toy {toy_level:.3e} ladder {ladder_level:.3e}; \
         residual toy {toy_residual:.3e} ladder {ladder_residual:.3e}; \
         orthonormality toy {toy_orthonormal:.3e} ladder {ladder_orthonormal:.3e}"
    );
}

/// **The complex-density Poisson contractions are the kernel's.** The mesh loop contracts complex
/// per-point densities where its predecessors walked [`home_cell_direct`] (the summed direct) and
/// [`home_cell_exchange`] (per destination) quartet by quartet. Both Poisson halves must return the
/// kernel's totals — regular plus background, the exchange with its `−½` restored — on a Hermitian
/// density with genuine imaginary parts: the real-density identity above does not cover a complex
/// contraction, and a wrong conjugate in the grouped exchange would surface here first.
#[test]
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in several matrices at once
fn the_complex_poisson_contractions_are_the_kernel() {
    let lattice = Lattice::cubic(4.0);
    let split = split();
    let basis = basis();
    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    let mut densities: Vec<HomeCellMatrix> = Vec::new();
    for q in 0..mesh.points() {
        let mut d: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
        d[0][0] = (0.5 + 0.03 * q as f64, 0.0);
        d[1][1] = (0.3 + 0.01 * q as f64, 0.0);
        let off = (0.13 + 0.01 * q as f64, 0.05 * (1.0 + q as f64));
        d[0][1] = off;
        d[1][0] = (off.0, -off.1);
        densities.push(d);
    }
    let prepared = prepare_pairs(&basis).unwrap();
    let mut worst = 0.0f64;
    // Direct: the summed-density contraction against the kernel walk's halves.
    let kernel_direct = home_cell_direct(&basis, &densities, mesh, &lattice, split).unwrap();
    let poisson_direct = summed_direct(&prepared, &lattice, &densities, 2);
    for i in 0..2 {
        for j in 0..2 {
            let want = (
                kernel_direct.regular[i][j].0 + kernel_direct.background[i][j].0,
                kernel_direct.regular[i][j].1 + kernel_direct.background[i][j].1,
            );
            worst = fmax(worst, fabs(poisson_direct[i][j].0 - want.0));
            worst = fmax(worst, fabs(poisson_direct[i][j].1 - want.1));
        }
    }
    // Exchange at one destination: kernel walk against the per-source Poisson sums.
    let destination = 3;
    let kernel_exchange =
        home_cell_exchange(&basis, &densities, mesh, destination, &lattice, split).unwrap();
    let mut poisson_exchange: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for q in 0..mesh.points() {
        let transfer = mesh.transfer(destination, q).unwrap();
        let contracted =
            poisson_exchange_complex_grouped(&prepared, &lattice, 2, &[&densities[q]], transfer);
        for i in 0..2 {
            for j in 0..2 {
                poisson_exchange[i][j].0 -= 0.5 * contracted[i][j].0;
                poisson_exchange[i][j].1 -= 0.5 * contracted[i][j].1;
            }
        }
    }
    for i in 0..2 {
        for j in 0..2 {
            let want = (
                kernel_exchange.regular[i][j].0 + kernel_exchange.background[i][j].0,
                kernel_exchange.regular[i][j].1 + kernel_exchange.background[i][j].1,
            );
            worst = fmax(worst, fabs(poisson_exchange[i][j].0 - want.0));
            worst = fmax(worst, fabs(poisson_exchange[i][j].1 - want.1));
        }
    }
    assert!(
        worst < 1e-9,
        "complex Poisson against the kernel walk differs by {worst:.3e}"
    );
}

/// **Folded transfers differ from the raw ones by a reciprocal lattice vector — and group exactly
/// when they should.** `point_fock` sweeps sources grouped by [`fold_transfer`]'s key; a key that
/// merged two genuinely different transfers (or split one transfer in two) would corrupt every
/// off-Γ Fock matrix by a grid relabelling. On the 2- and 3-point meshes: the fold differs from
/// the transfer by integer fractional coordinates, and equal keys mean equal folded fractions.
#[test]
#[allow(clippy::needless_range_loop)] // the axis names the message; `shift` is indexed by position
fn folded_transfers_differ_by_reciprocal_lattice_vectors() {
    let cubic = Lattice::cubic(4.0);
    let skewed =
        Lattice::new([[7.0, 0.0, 0.0], [2.0, 6.5, 0.0], [1.0, 2.0, 6.0]]).expect("a skewed cell");
    for lattice in [&cubic, &skewed] {
        let rows = lattice.rows();
        let frac = |t: [f64; 3]| -> [f64; 3] {
            core::array::from_fn(|axis| {
                (t[0] * rows[axis][0] + t[1] * rows[axis][1] + t[2] * rows[axis][2]) / (2.0 * PI)
            })
        };
        for order in [2, 3] {
            let mesh = MonkhorstPack::new(order, lattice).unwrap();
            for destination in 0..mesh.points() {
                for source in 0..mesh.points() {
                    let raw = mesh.transfer(destination, source).unwrap();
                    let (key, folded) = fold_transfer(lattice, raw);
                    let shift = frac([raw[0] - folded[0], raw[1] - folded[1], raw[2] - folded[2]]);
                    for axis in 0..3 {
                        let nearest = round_bounded(shift[axis]);
                        assert!(
                            fabs(shift[axis] - nearest) < 1e-9,
                            "fold shift not integral on axis {axis}: {}",
                            shift[axis]
                        );
                    }
                    assert!(
                        key.0.abs() <= 4096 && key.1.abs() <= 4096 && key.2.abs() <= 4096,
                        "fold key out of the first zone: {key:?}"
                    );
                }
            }
        }
    }
    // The ±½ seam folds together: on the 2-mesh every ±½ component lands on one representative.
    let mesh = MonkhorstPack::new(2, &cubic).unwrap();
    let mut keys: Vec<(i64, i64, i64)> = Vec::new();
    for destination in 0..mesh.points() {
        for source in 0..mesh.points() {
            let (key, _) = fold_transfer(&cubic, mesh.transfer(destination, source).unwrap());
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    assert_eq!(
        keys.len(),
        8,
        "the 2-mesh folds to eight transfers, got {}: {keys:?}",
        keys.len()
    );
}

/// **A mesh point's Fock matrix is the kernel's, folded transfers and all.** `point_fock` groups
/// sources by folded transfer and sweeps each group once against the summed direct; this builds
/// every destination's matrix that way and against `h + home_cell_direct + home_cell_exchange`
/// quartet by quartet, on distinct Hermitian densities with genuine imaginary parts. The 2-mesh has
/// no Γ point, so no destination takes the assembly branch — the gate is the off-Γ path whole.
#[test]
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in several matrices at once
fn point_fock_is_the_kernel_at_every_destination() {
    let lattice = Lattice::cubic(4.0);
    let split = split();
    let basis = basis();
    let sites = sites();
    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    let mut densities: Vec<HomeCellMatrix> = Vec::new();
    for q in 0..mesh.points() {
        let mut d: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
        d[0][0] = (0.11 + 0.01 * q as f64, 0.0);
        d[1][1] = (0.09 + 0.005 * q as f64, 0.0);
        let off = (
            0.02 * (q % 3) as f64 - 0.01,
            0.04 * ((q % 2) as f64 - 0.5) + 0.01 * q as f64,
        );
        d[0][1] = off;
        d[1][0] = (off.0, -off.1);
        densities.push(d);
    }
    let (one, _, _) = home_one_electron(&basis, &sites, &lattice, split);
    let prepared = prepare_pairs(&basis).unwrap();
    let direct = summed_direct(&prepared, &lattice, &densities, 2);
    let kernel_direct = home_cell_direct(&basis, &densities, mesh, &lattice, split).unwrap();
    let mut worst = 0.0f64;
    for destination in 0..mesh.points() {
        let got = point_fock(
            &basis,
            &densities,
            mesh,
            destination,
            &lattice,
            &one,
            &prepared,
            &direct,
            None,
        )
        .unwrap();
        let kernel_exchange =
            home_cell_exchange(&basis, &densities, mesh, destination, &lattice, split).unwrap();
        for i in 0..2 {
            for j in 0..2 {
                let want = (
                    one[i][j]
                        + kernel_direct.regular[i][j].0
                        + kernel_direct.background[i][j].0
                        + kernel_exchange.regular[i][j].0
                        + kernel_exchange.background[i][j].0,
                    kernel_direct.regular[i][j].1
                        + kernel_direct.background[i][j].1
                        + kernel_exchange.regular[i][j].1
                        + kernel_exchange.background[i][j].1,
                );
                worst = fmax(worst, fabs(got[i][j].0 - want.0));
                worst = fmax(worst, fabs(got[i][j].1 - want.1));
            }
        }
    }
    assert!(
        worst < 1e-9,
        "point Fock against the kernel walk differs by {worst:.3e}"
    );
}
