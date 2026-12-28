//! B3.25: the two ladders.
//!
//! A single number cannot say whether it is converged, and this model has two independent axes: the `k`-mesh, which
//! is a quadrature of the zone, and the box, which is a physical change of the cell. The gates below run both and then
//! compare them — the comparison is the rung's claim, and it is what tells a later rung which axis to spend on.
//!
//! Every rung uses one `s` shell. That is not a shortcut for the sake of speed: with one shell the density is fixed by
//! `S` alone, so the self-consistent part settles in a single pass and what the numbers below measure is the energy's
//! dependence on the mesh and on the box, with no mixing history in them. The self-consistency of a density that
//! actually moves is B3.24's gate, and this rung does not repeat it.

use super::mesh_scf_tests::cheap;
use super::*;
use alloc::vec;

/// The production split rule of B3.14, as the `k = 0` tests use it: derived, so two of them at different `α`
/// differ in every count and the comparison between them is a comparison of two real summations. It is also the
/// expensive way to build a split — a derived `α = 1.0` is eleven reciprocal shells, three images and the full
/// quadrature against the cheap split's two, one and eight — so only the gate that is *about* the split uses it.
fn derived(side: f64, alpha: f64) -> Split {
    periodic_fock_tests::split(side, alpha, 4.0)
}

/// One rung of a ladder: the converged solve for a cell, a side and a mesh order.
pub(super) fn rung(
    basis: &[Function],
    sites: &[Site],
    side: f64,
    order: usize,
    split: Split,
) -> MeshScf {
    let mesh =
        MonkhorstPack::new(order, &Lattice::cubic(side)).expect("a mesh order in one to four");
    let points = mesh.points();
    // Heap, not ~4.5 MB of fixed array on a two-MiB test-thread stack.
    let mut density = vec![[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; MAX_MESH_POINTS];
    mesh_scf(
        basis,
        &mut density[..points],
        sites,
        mesh,
        &Lattice::cubic(side),
        split,
        2,
        40,
    )
    .expect("a positive side, a split with images, and a closed shell")
}

/// **The mesh is the larger error — which is the opposite of what this rung predicted.** Two ladders on one cell:
/// orders 1, 2, 3 at a fixed side, and sides 3, 4, 5 at a fixed order. The first version of this gate asserted
/// that the box step between sides 4 and 5 would be the larger of the two, on the reasoning that a box is a
/// physical change of the cell and a mesh is a quadrature of the zone; the gate printed both numbers and the
/// prediction was wrong. At orders two to three the mesh moves this cell's energy by more than sides four to five
/// do, so a later rung that wants one number to trust refines the **mesh** first, and the section says so.
#[test]
fn the_mesh_step_is_the_larger_error() {
    let (basis, sites) = cell();

    // The `k`-ladder at one box.
    let side = 5.0;
    let split = cheap();
    let mut orders = [0.0f64; 3];
    for (index, order) in [1usize, 2, 3].iter().enumerate() {
        let solved = rung(&basis, &sites, side, *order, split);
        assert!(
            solved.converged,
            "order {order} used {} passes and stopped",
            solved.iterations
        );
        assert!(
            solved.stationarity < 1e-8,
            "order {order}: the returned density is {:.3e} from stationary",
            solved.stationarity
        );
        assert!(
            fabs(solved.electrons - 2.0) < 1e-10,
            "order {order}: the density holds {:.15} electrons",
            solved.electrons
        );
        orders[index] = solved.energy;
    }
    let coarse = fabs(orders[1] - orders[0]);
    let fine = fabs(orders[2] - orders[1]);
    assert!(
        coarse > 1e-8,
        "orders one and two give {:.15} and {:.15}: the wavevector does nothing",
        orders[0],
        orders[1]
    );
    assert!(
        fine > 1e-8,
        "orders two and three give {:.15} and {:.15}: the finer mesh is doing nothing",
        orders[1],
        orders[2]
    );

    // The box ladder at one mesh.
    let mut boxes = [0.0f64; 3];
    for (index, edge) in [3.0f64, 4.0, 5.0].iter().enumerate() {
        let solved = rung(&basis, &sites, *edge, 2, cheap());
        assert!(
            solved.converged,
            "side {edge}: the loop used {} passes and stopped",
            solved.iterations
        );
        assert!(
            solved.stationarity < 1e-8,
            "side {edge}: the returned density is {:.3e} from stationary",
            solved.stationarity
        );
        boxes[index] = solved.energy;
    }
    for near in 0..3 {
        for far in (near + 1)..3 {
            let gap = fabs(boxes[near] - boxes[far]);
            assert!(
                gap > 1e-8,
                "sides {} and {} give {:.15} and {:.15}: the box is doing nothing",
                near + 3,
                far + 3,
                boxes[near],
                boxes[far]
            );
        }
    }
    let box_step = fabs(boxes[2] - boxes[1]);
    assert!(
        box_step > 1e-8,
        "the box step between sides four and five is {box_step:.3e}: the box is doing nothing"
    );
    assert!(
        fine > box_step,
        "the mesh step is {fine:.3e}, the box step {box_step:.3e}: the box is the larger error"
    );
}

/// **A converged energy does not depend on the Ewald split.** Two splits derived from the same rule at `α = 1.0`
/// and `α = 0.8` differ in every count — real-space images, reciprocal shells and quadrature order — and the
/// converged mesh energy must agree, because `α` is a way of writing one sum and not a property of the cell. This
/// is the gate that says the number is about the cell rather than about the summation: a background term in the
/// wrong place, a missing `κZS`, or the `charge_term` folded into the energy would all leave an `α`-dependence
/// with nowhere to cancel.
#[test]
fn the_converged_energy_does_not_depend_on_the_split() {
    let side = 5.0;
    let (basis, sites) = cell();
    let first = derived(side, 1.0);
    let second = derived(side, 0.8);
    let differed = first.images != second.images
        || first.harmonics != second.harmonics
        || first.order != second.order;
    assert!(
        differed,
        "the two splits are the same rule at the same alpha: nothing is being compared"
    );
    let one = rung(&basis, &sites, side, 2, first);
    let two = rung(&basis, &sites, side, 2, second);
    assert!(one.converged && two.converged, "a loop stopped early");
    assert!(
        fabs(one.energy) > 1e-2,
        "the energy is {:.3e}, too small for the agreement to mean anything",
        one.energy
    );
    let band = fabs(one.energy - two.energy);
    assert!(
        band < 1e-6,
        "the splits give {:.15} and {:.15} (band {band:.3e}): the energy is a split's",
        one.energy,
        two.energy
    );
}
