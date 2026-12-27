use super::*;
use alloc::vec;
use alloc::vec::Vec;

#[test]
fn mesh_weights_and_inversion() {
    for order in 1..=4 {
        let mesh = MonkhorstPack::new(order, &Lattice::cubic(6.0)).unwrap();
        let mut sum = 0.0;
        for i in 0..mesh.points() {
            let (k, weight) = mesh.point(i).unwrap();
            let (opposite, _) = mesh.point(mesh.points() - 1 - i).unwrap();
            sum += weight;
            for (a, b) in k.into_iter().zip(opposite) {
                let residue = fabs(a + b);
                assert!(residue < 1e-15, "mesh inversion residue {residue:.3e}");
            }
            let zero = mesh.transfer(i, i).unwrap();
            let residue = zero.into_iter().map(fabs).fold(0.0, helicity_dmath::fmax);
            assert!(residue == 0.0, "self-transfer residue {residue:.3e}");
        }
        let residue = fabs(sum - 1.0);
        assert!(residue < 1e-14, "mesh weight residue {residue:.3e}");
    }
}

#[test]
fn mesh_background_support_has_one_source_per_destination() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = Split {
        alpha: 0.8,
        images: 2,
        harmonics: 5,
        order: QUADRATURE_ORDER,
    };
    let primitive = Primitive::s([0.0; 3], 1.0);
    let s = Function::new(&[primitive], &[1.0]);
    let gamma = home_cell_pair_kernel(&s, &s, &s, &s, &lattice, split, [0.0; 3])
        .unwrap()
        .background;
    assert!(fabs(gamma) > 1e-3, "Γ background {gamma:.3e}");
    for order in 1..=4 {
        let mesh = MonkhorstPack::new(order, &lattice).unwrap();
        let mut background = 0.0;
        for source in 0..mesh.points() {
            let (_, w) = mesh.point(source).unwrap();
            let transfer = mesh.transfer(0, source).unwrap();
            let value = home_cell_pair_kernel(&s, &s, &s, &s, &lattice, split, transfer).unwrap();
            background += w * value.background;
        }
        let residue = fabs(background * mesh.points() as f64 - gamma);
        assert!(
            residue < 1e-14,
            "weighted background scaling residue {residue:.3e}"
        );
    }
}

/// Two shells, one tight and one diffuse, so the contraction is not a single number in disguise.
fn pair_basis() -> [Function; 2] {
    [
        Function::new(&[Primitive::s([0.0; 3], 1.1)], &[1.0]),
        Function::new(&[Primitive::s([1.3, 0.0, 0.0], 0.7)], &[1.0]),
    ]
}

/// A density that is complex and **not** symmetric, with the closed-shell factor already in it: a dropped
/// imaginary part, a transposed contraction and a missing factor of two all move it.
fn pair_density() -> HomeCellMatrix {
    let mut density = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let real = [[0.7, 0.15], [0.25, 0.4]];
    for i in 0..2 {
        for j in 0..2 {
            density[i][j] = (real[i][j], 0.3 * real[j][i]);
        }
    }
    density
}

/// **One mesh point is B3.20's assembly.** At `order = 1` the mesh holds a single point, every transfer is zero,
/// and the interaction must equal the Fock contraction of `lattice_eri` — the contracted `k = 0` integral, a
/// different entry point on the same kernel. The two routes share that integral and nothing else: no phases, no
/// mesh weights, no direct/exchange bookkeeping, so what the agreement measures is the assembly.
///
/// Both halves are compared *including the background*, which is the term a mesh at one point cannot drop, and
/// the value is asserted non-vacuous first.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in three matrices at once
#[test]
fn the_one_point_mesh_is_the_k_zero_assembly() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = Split {
        alpha: 0.9,
        images: 2,
        harmonics: 5,
        order: QUADRATURE_ORDER,
    };
    let basis = pair_basis();
    let points = [pair_density()];
    let mesh = MonkhorstPack::new(1, &lattice).unwrap();
    let got = home_cell_interaction(&basis, &points, mesh, 0, &lattice, split).unwrap();
    let mut want = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..2 {
        for j in 0..2 {
            let mut whole = (0.0, 0.0);
            for l in 0..2 {
                for s in 0..2 {
                    let direct =
                        lattice_eri(&basis[i], &basis[j], &basis[l], &basis[s], &lattice, split);
                    let exchange =
                        lattice_eri(&basis[i], &basis[l], &basis[j], &basis[s], &lattice, split);
                    whole.0 += points[0][l][s].0 * (direct - 0.5 * exchange);
                    whole.1 += points[0][l][s].1 * (direct - 0.5 * exchange);
                }
            }
            want[i][j] = whole;
        }
    }
    assert!(
        fabs(want[0][0].0) > 1e-3,
        "the reference assembly is {:.3e}, which is too small for the agreement to mean anything",
        want[0][0].0
    );
    for i in 0..2 {
        for j in 0..2 {
            let mine = (
                got.regular[i][j].0 + got.background[i][j].0,
                got.regular[i][j].1 + got.background[i][j].1,
            );
            let scale = fabs(want[i][j].0) + fabs(want[i][j].1) + 1.0;
            assert!(
                fabs(mine.0 - want[i][j].0) <= 1e-12 * scale
                    && fabs(mine.1 - want[i][j].1) <= 1e-12 * scale,
                "at ({i}, {j}) the mesh gives {:+.15}{:+.15}i against the assembly {:+.15}{:+.15}i",
                mine.0,
                mine.1,
                want[i][j].0,
                want[i][j].1
            );
        }
    }
}

/// **The direct term is one matrix and the exchange is not.** [`home_cell_direct`] takes no destination because
/// it does not depend on one — that independence is the whole of the 64× saving in #333's review — while the
/// exchange differs from point to point, which is what makes the two halves worth separating.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in two matrices at once
#[test]
fn the_direct_term_does_not_know_the_destination() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = Split {
        alpha: 0.9,
        images: 2,
        harmonics: 4,
        order: QUADRATURE_ORDER,
    };
    let basis = pair_basis();
    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    // One density per mesh point, and a different one at each: with the *same* density at every point the
    // exchange is destination-independent too, because the set of transfers `destination − q` is the same set
    // for every destination and the sum over a constant density cannot tell them apart. The gate is about the
    // arrangement, so the density has to have one.
    let mut points = [pair_density(); 8];
    for (q, d) in points.iter_mut().enumerate() {
        let weight = 1.0 + 0.25 * q as f64;
        for row in d.iter_mut().take(2) {
            for entry in row.iter_mut().take(2) {
                *entry = (entry.0 * weight, entry.1 * weight);
            }
        }
    }
    let direct = home_cell_direct(&basis, &points, mesh, &lattice, split).unwrap();
    assert!(
        fabs(direct.regular[0][0].0) > 1e-3,
        "the direct matrix is {:.3e}, too small to measure against",
        direct.regular[0][0].0
    );
    let mut first = [[(0.0, 0.0); 2]; 2];
    let mut magnitude = 0.0;
    let mut spread = 0.0;
    for destination in 0..mesh.points() {
        let exchange =
            home_cell_exchange(&basis, &points, mesh, destination, &lattice, split).unwrap();
        for i in 0..2 {
            for j in 0..2 {
                let here = exchange.regular[i][j];
                if destination == 0 {
                    first[i][j] = here;
                    let abs = fabs(here.0) + fabs(here.1);
                    if abs > magnitude {
                        magnitude = abs;
                    }
                } else {
                    let step = fabs(here.0 - first[i][j].0) + fabs(here.1 - first[i][j].1);
                    if step > spread {
                        spread = step;
                    }
                }
            }
        }
    }
    assert!(
        magnitude > 1e-6,
        "the exchange matrix is {magnitude:.3e} at the first point, too empty to measure"
    );
    assert!(
        spread > 1e-9,
        "the exchange moved by {spread:.3e} between mesh points, so the destination does nothing"
    );
}

/// A **Hermitian** density with a non-zero imaginary part, which `pair_density` deliberately is not: the trace of
/// a product with a non-Hermitian matrix would fail a Hermiticity assertion for a reason that has nothing to do
/// with the assembly.
fn hermitian_density() -> HomeCellMatrix {
    let mut density = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    density[0][0] = (0.7, 0.0);
    density[1][1] = (0.4, 0.0);
    density[0][1] = (0.15, 0.25);
    density[1][0] = (0.15, -0.25);
    density
}

/// A **real symmetric** density: the exchange half is checked with this one, and the reason is in the gate.
fn real_density() -> HomeCellMatrix {
    let mut density = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    density[0][0] = (0.7, 0.0);
    density[1][1] = (0.4, 0.0);
    density[0][1] = (0.15, 0.0);
    density[1][0] = (0.15, 0.0);
    density
}

/// **The matrix the interaction fills is Hermitian**, which is the assumption every spectrum this ladder has
/// quoted rests on: `complex_eigen` diagonalises through a Hermitian embedding, and a matrix that is not Hermitian
/// gives levels that do not pair and bands that are not bands. Nothing asserted it before this gate — a dropped
/// conjugate, a transposed contraction of the density, or a background term taken from the wrong pair all give a
/// matrix that every gate above this one would have accepted.
///
/// The two halves are checked separately, with two densities, and the split is the honest part. The **direct**
/// half is asserted for a complex Hermitian density to **1e−12**, because at zero transfer the integrals are real
/// and symmetric and a complex density tests the contraction and nothing else. The **exchange** half is asserted
/// for a **real symmetric** density to **1e−10** — every transfer is non-zero, so the kernel is complex and the
/// assertion is about the arrangement of the four indices — while the complex-density case is deliberately not
/// asserted: the exchange's transfer convention has to be settled against B3.22's derived formula first, and
/// §B3.29 says so rather than hiding it behind a loose band here.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in two matrices at once
#[test]
fn the_home_cell_matrix_is_hermitian() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = Split {
        alpha: 0.9,
        images: 1,
        harmonics: 2,
        order: 8,
    };
    let basis = pair_basis();
    let mesh = MonkhorstPack::new(2, &lattice).unwrap();

    let complex_points = [hermitian_density(); 8];
    let direct = home_cell_direct(&basis, &complex_points, mesh, &lattice, split).unwrap();
    let mut direct_worst = 0.0;
    for i in 0..2 {
        for j in 0..2 {
            let here = direct.regular[i][j];
            let there = direct.regular[j][i];
            let scale = 1.0 + fabs(here.0) + fabs(here.1);
            let step = fabs(here.0 - there.0) + fabs(here.1 + there.1);
            assert!(
                step <= 1e-12 * scale,
                "the direct half gives ({i}, {j}) as {:+.15}{:+.15}i \
                     against {:+.15}{:+.15}i at ({j}, {i})",
                here.0,
                here.1,
                there.0,
                there.1
            );
            if step > direct_worst {
                direct_worst = step;
            }
        }
    }
    assert!(
        fabs(direct.regular[0][0].0) > 1e-3,
        "the direct matrix is {:.3e}, too small for the comparison to mean anything",
        direct.regular[0][0].0
    );

    let real_points = [real_density(); 8];
    let mut biggest_imaginary = 0.0;
    let mut exchange_worst = 0.0;
    for destination in 0..mesh.points() {
        let exchange =
            home_cell_exchange(&basis, &real_points, mesh, destination, &lattice, split).unwrap();
        for i in 0..2 {
            for j in 0..2 {
                let imaginary = fabs(exchange.regular[i][j].1);
                if imaginary > biggest_imaginary {
                    biggest_imaginary = imaginary;
                }
                let here = exchange.regular[i][j];
                let there = exchange.regular[j][i];
                let scale = 1.0 + fabs(here.0) + fabs(here.1);
                let step = fabs(here.0 - there.0) + fabs(here.1 + there.1);
                assert!(
                    step <= 1e-10 * scale,
                    "the exchange at point {destination} gives ({i}, {j}) as \
                         {:+.15}{:+.15}i against {:+.15}{:+.15}i at ({j}, {i})",
                    here.0,
                    here.1,
                    there.0,
                    there.1
                );
                if step > exchange_worst {
                    exchange_worst = step;
                }
            }
        }
    }
    assert!(
        biggest_imaginary > 1e-6,
        "the largest imaginary entry in the exchange is {biggest_imaginary:.3e}",
    );
    assert!(
        direct_worst < 1e-12 && exchange_worst < 1e-10,
        "the direct half is {direct_worst:.3e}, the exchange {exchange_worst:.3e}",
    );
}

/// **The exchange is the kernel at the transfer to its source, with a factor of `−½`.** The Hermiticity gate above
/// says the matrix is symmetric in the way a Fock matrix has to be, and says nothing about *which* object fills
/// it: a transfer taken as `source − destination`, a factor of `−1` instead of `−½`, or the two middle indices
/// swapped are all Hermitian. So this gate takes a density with exactly one non-zero entry, at one source point,
/// and reassembles by hand the single term the loop is supposed to contribute — which is the convention written
/// into the code rather than into a comment, and the convention the two-wavevector term will have to reduce to.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in one matrix
#[test]
fn the_exchange_is_the_kernel_at_the_transfer_to_its_source() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = Split {
        alpha: 0.9,
        images: 1,
        harmonics: 2,
        order: 8,
    };
    let basis = pair_basis();
    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    let destination = 0;
    let source = 1;
    // Heap again: eight matrices do not belong on a two-MiB test-thread stack.
    let mut points = vec![[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 8];
    let rho = (0.6, -0.25);
    points[source][1][0] = rho;
    let got = home_cell_exchange(&basis, &points, mesh, destination, &lattice, split).unwrap();
    let transfer = mesh.transfer(destination, source).unwrap();
    let kernel = home_cell_pair_kernel(
        &basis[0], &basis[1], &basis[0], &basis[0], &lattice, split, transfer,
    )
    .unwrap();
    let value = (
        kernel.real.0 + kernel.reciprocal.0,
        kernel.real.1 + kernel.reciprocal.1,
    );
    let term = complex_product(rho, value);
    let want = (-0.5 * term.0, -0.5 * term.1);
    let scale = 1.0 + fabs(want.0) + fabs(want.1);
    assert!(
        fabs(want.0) + fabs(want.1) > 1e-9,
        "the hand reassembled term is {:.3e}, too small to be a gate",
        fabs(want.0) + fabs(want.1)
    );
    let here = got.regular[0][0];
    assert!(
        fabs(here.0 - want.0) + fabs(here.1 - want.1) <= 1e-12 * scale,
        "the loop gives ({}, {}) as {:+.15}{:+.15}i against {:+.15}{:+.15}i by hand",
        destination,
        source,
        here.0,
        here.1,
        want.0,
        want.1
    );
    // The background piece is contracted without the conjugation the regular half is given, so it is compared
    // separately: it is the term a sign error in `G = 0` bookkeeping would move and leave the regular half alone.
    let want_background = (
        -0.5 * rho.0 * kernel.background,
        -0.5 * rho.1 * kernel.background,
    );
    let here = got.background[0][0];
    assert!(
        fabs(here.0 - want_background.0) + fabs(here.1 - want_background.1) <= 1e-12 * scale,
        "the background gives {:+.15}{:+.15}i against {:+.15}{:+.15}i by hand",
        here.0,
        here.1,
        want_background.0,
        want_background.1
    );
}

/// Mirror a density through the mesh's inversion: `out[mirror(q)] = points[q]`, where `mirror(q)` is the point
/// with `−k_q`. `mesh_weights_and_inversion` asserts that pairing for every order, so this is a permutation and not
/// an approximation.
fn turned(points: &[HomeCellMatrix], mesh: MonkhorstPack) -> Vec<HomeCellMatrix> {
    // Heap, not `[HomeCellMatrix; 8]`: one matrix is 66 x 66 x 16 bytes (~68 kB), eight of them are ~0.5 MB,
    // and a fixed array that size on a two-MiB test-thread stack is how this test overflowed (ee74ad2, CI run
    // on 2026-12-25). `vec!` builds in place on the heap; the element temporary is one matrix wide.
    let mut out = vec![[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; points.len()];
    for (q, point) in points.iter().enumerate() {
        out[mesh.points() - 1 - q] = *point;
    }
    out
}

/// **The exchange's transfer is a gauge choice, and every gate in this ladder is blind to it.** B3.22's derivation
/// writes the exact object as `Σ_a Σ_d e^{−ik₂·a + ik₄·d} · ewald_eri_at(μ, ν_a, λ, σ_d, K)` with `K = k₁ + k₂`;
/// the home-cell model is the single term `a = d = 0` and keeps `K`. With the phases dropped there is nothing left
/// to fix `K`, and the exchange passes `destination − source`. Whether that is the same object as `k + k'` is
/// decided by the phases — which the model drops.
///
/// On a mesh whose points are closed under inversion, summing `destination − source` against a density `D` is the
/// same arithmetic as summing it against `D` composed with the inversion: the second is the first with `q` renamed.
/// So the two conventions differ exactly when the density is not inversion-symmetric. This gate measures that, and
/// it is why no earlier gate has seen the question: the one-point gates have every transfer zero, the mesh gates
/// use densities that are inversion-symmetric to the last bit, and B3.23's complex bands are the first numbers in
/// the tree that are not.
///
/// The first assertion is the blindness, at **1e−12**, on a density that is the *same real matrix at every point*
/// — the case three rungs of gates have run on. The second is the size of what blindness costs, on a complex
/// density that is not symmetric under the inversion, asserted above **1e−6** and reported as a number. Neither
/// says which convention is right: that needs the phases, and the phases are the term this model drops.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in one matrix
#[test]
fn the_transfer_convention_is_a_gauge_choice() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = Split {
        alpha: 0.9,
        images: 1,
        harmonics: 2,
        order: 8,
    };
    let basis = pair_basis();
    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    let destination = 1;

    // Heap again, for the same reason: eight matrices are half a megabyte.
    let symmetric = vec![real_density(); 8];
    let mirrored = turned(&symmetric, mesh);
    let straight = home_cell_exchange(&basis, &symmetric, mesh, destination, &lattice, split)
        .expect("the straight sum");
    let through = home_cell_exchange(&basis, &mirrored, mesh, destination, &lattice, split)
        .expect("the mirrored sum");
    let mut size = 0.0;
    let mut blind = 0.0;
    for i in 0..2 {
        for j in 0..2 {
            let here = straight.regular[i][j];
            let there = through.regular[i][j];
            let step = fabs(here.0 - there.0) + fabs(here.1 - there.1);
            if step > blind {
                blind = step;
            }
            let magnitude = fabs(here.0) + fabs(here.1);
            if magnitude > size {
                size = magnitude;
            }
        }
    }
    assert!(
        size > 1e-6,
        "the exchange is {size:.3e}, too small for the comparison to mean anything"
    );
    assert!(
        blind < 1e-12,
        "an inversion-symmetric density tells the two conventions apart by {blind:.3e}, \
             which it must not: they are the same sum renamed"
    );

    // Complex, Hermitian, and different at each point: `D(−k) = D(k)` fails, so the rename is not a symmetry.
    let mut twisted = vec![hermitian_density(); 8];
    for (q, point) in twisted.iter_mut().enumerate() {
        let weight = 1.0 + 0.4 * q as f64;
        for row in point.iter_mut().take(2) {
            for entry in row.iter_mut().take(2) {
                *entry = (entry.0 * weight, entry.1 * weight);
            }
        }
    }
    let mirror = turned(&twisted, mesh);
    let straight = home_cell_exchange(&basis, &twisted, mesh, destination, &lattice, split)
        .expect("the straight sum");
    let through = home_cell_exchange(&basis, &mirror, mesh, destination, &lattice, split)
        .expect("the mirrored sum");
    let mut apart = 0.0;
    for i in 0..2 {
        for j in 0..2 {
            let step = fabs(straight.regular[i][j].0 - through.regular[i][j].0)
                + fabs(straight.regular[i][j].1 - through.regular[i][j].1);
            if step > apart {
                apart = step;
            }
        }
    }
    assert!(
        apart > 1e-6,
        "a complex density that is not inversion-symmetric moves the two conventions by \
             {apart:.3e}: then the transfer is carrying the phases and not standing in for them"
    );
}

/// **A mesh the density does not match is refused, not reported as nothing to do.** The four cases a caller can
/// get wrong are a density of the wrong length, a destination outside the mesh, a side that disagrees with the
/// mesh's scale, and — the one that used to panic — any of them reaching a kernel with an index out of range.
#[test]
fn a_mesh_the_density_does_not_match_is_refused() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = Split {
        alpha: 0.9,
        images: 1,
        harmonics: 2,
        order: 8,
    };
    let basis = pair_basis();
    let short = [pair_density()];
    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    assert!(
        matches!(
            home_cell_direct(&basis, &short, mesh, &lattice, split),
            Err(EwaldError::Mesh { .. })
        ),
        "a density of the wrong length was accepted"
    );
    let full = [pair_density(); 8];
    assert!(
        matches!(
            home_cell_exchange(&basis, &full, mesh, mesh.points(), &lattice, split),
            Err(EwaldError::Mesh { .. })
        ),
        "a destination outside the mesh was accepted"
    );
    assert!(
        matches!(
            home_cell_direct(&basis, &full, mesh, &Lattice::cubic(side * 1.001), split),
            Err(EwaldError::Mesh { .. })
        ),
        "a side that disagrees with the mesh's scale was accepted"
    );
}
