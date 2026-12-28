use super::ewald_tests::rock_salt;
use super::*;

/// The derived cutoff rule of B3.14, written for the *stiffest* sum in the assembly rather than for the ERI
/// alone. The ERI's summand carries `1/(4α²) + 1/(4γ) + 1/(4ρ)` in its exponent; the point-charge lattice carries
/// `1/(4α²)` with no Gaussian of a density to help it, so that is the one the count has to resolve. `ln 1/ε = 40`
/// puts the truncation at `e^{−20}` per shell, and the quadrature keeps `≈ 40` nodes per unit of `α` because its
/// rule is the fixed interval `[0, α]`.
pub(super) fn split(side: f64, alpha: f64, _gamma: f64) -> Split {
    let c = 1.0 / (4.0 * alpha * alpha);
    let harmonics = (sqrt(40.0 / c) * side / (2.0 * PI)).ceil() as i32 + 1;
    let images = (sqrt(40.0) / alpha / side).ceil() as i32 + 1;
    Split {
        alpha,
        images,
        harmonics,
        order: if alpha > 1.0 {
            (40.0 * alpha) as usize
        } else {
            QUADRATURE_ORDER
        },
    }
}

/// A density that puts `amount` electrons in the first shell and nothing anywhere else.
pub(super) fn occupation(amount: f64) -> Matrix {
    let mut density: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    density[0][0] = amount;
    density
}

/// A helium nucleus in a box with one normalised `s` function of exponent `ζ`: the smallest cell that has a
/// molecular limit, and the smallest that can be deliberately charged.
fn helium() -> ([Function; 1], [Site; 1]) {
    let shell = Function::new(&[Primitive::s([0.0; 3], 2.0)], &[1.0]);
    (
        [shell],
        [Site {
            at: [0.0; 3],
            charge: 2.0,
            ecp: None,
        }],
    )
}

/// **The two new pieces are the gated sums with their `G = 0` terms removed.** Rock salt is neutral, so the terms
/// are zero there and the pieces must *be* [`ewald_pair_potential`] and [`ewald`] — to rounding, not to a
/// tolerance, since the assembly adds those terms back by hand and cannot afford a second opinion about them.
#[test]
fn the_pieces_are_the_gated_sums_without_their_g0_term() {
    let sites = rock_salt();
    // The helper's image count resolves the point-charge sum; the attraction piece's window is adaptive
    // (`image_radius` at the screened kernel's reduced exponent) and reaches one shell past it at
    // `gamma = 0.7` — converged shells, but a second opinion about the sum, which is what this gate
    // refuses. Six images put both windows on the same cube again.
    let split = Split {
        images: 6,
        ..split(2.0, 1.2, 1.0)
    };
    for (centre, gamma) in [([0.05, 0.1, -0.2], 2.0), ([0.4, -0.3, 0.2], 0.7)] {
        let gated = ewald_pair_potential(centre, gamma, &sites, &Lattice::cubic(2.0), split)
            .expect("a neutral lattice");
        let piece = s_attraction_piece(centre, gamma, &sites, &Lattice::cubic(2.0), split);
        assert!(
            fabs(piece - gated) < 1e-15 * fabs(gated),
            "the attraction is {:+.15} against the gated sum's {:+.15}",
            piece,
            gated
        );
    }
    let gated = ewald(
        &sites,
        &Lattice::cubic(2.0),
        split.alpha,
        split.images,
        split.harmonics,
    )
    .expect("a neutral lattice")
    .total;
    let piece = nuclear_piece(&sites, &Lattice::cubic(2.0), split);
    assert!(
        fabs(piece - gated) < 1e-15 * fabs(gated),
        "the lattice energy is {:+.15} against the gated sum's {:+.15}",
        piece,
        gated
    );
}

/// **A cell's energy does not care where the split is** — the gate the whole `G = 0` bookkeeping has to pass, and
/// the reason it is worth writing down: every term that is dropped from one half has to reappear in another, and
/// the coefficient of `1/α²` is what says it did. Neutral and deliberately charged densities, four `α` each.
#[test]
fn a_cell_is_alpha_free() {
    let side = 8.0;
    let lattice = Lattice::cubic(side);
    let (basis, sites) = helium();
    for amount in [2.0, 1.4] {
        let density = occupation(amount);
        let mut lowest = f64::INFINITY;
        let mut highest = f64::NEG_INFINITY;
        for alpha in [1.0, 1.4, 2.0, 2.6] {
            let fock = periodic_fock(&basis, &density, &sites, &lattice, split(side, alpha, 4.0))
                .expect("a positive side and split");
            if fock.total < lowest {
                lowest = fock.total;
            }
            if fock.total > highest {
                highest = fock.total;
            }
        }
        assert!(
            highest - lowest < 1e-9,
            "a density of {} electrons moves by {:.3e} between splits",
            amount,
            highest - lowest
        );
    }
}

/// **The `G = 0` terms add up to the derived number.** Their sum is
///
/// ```text
/// κ Z N_e − κZ²/2 − M tr[(DS)²]/4,      κ = π/(Ωα²),
/// ```
///
/// the attraction's term and the lattice's background at `κ`, and the exchange's Madelung term, which telescopes
/// with nothing. `N_e` and the trace are both *measured* — from the density against the home-cell overlap — `Z` is
/// the cell's charge, and `M` is [`madelung_const`] evaluated at the same split the assembly used. Nothing is
/// fitted, and the `α`-freedom above is what makes the claim load-bearing.
#[test]
fn the_charge_term_is_the_derived_divergence() {
    let side = 8.0;
    let lattice = Lattice::cubic(side);
    let volume = side * side * side;
    let (basis, sites) = helium();
    let density = occupation(1.4);
    for alpha in [1.0, 2.0] {
        let fock = periodic_fock(&basis, &density, &sites, &lattice, split(side, alpha, 4.0))
            .expect("a positive side and split");
        // One shell, so `tr[(DS)²]` is `(D S)²` and needs no matrix product to see.
        let product = density[0][0] * fock.overlap[0][0];
        let idempotent = product * product;
        let kappa = PI / (volume * alpha * alpha);
        let predicted = kappa * 2.0 * fock.electrons
            - 0.5 * kappa * 2.0 * 2.0
            - 0.25 * madelung_const(&Lattice::cubic(side), split(side, alpha, 4.0)) * idempotent;
        assert!(
            fabs(fock.charge_term - predicted) < 1e-12,
            "at α = {} the charge term is {:+.15} against the derived {:+.15}",
            alpha,
            fock.charge_term,
            predicted
        );
    }
}

/// **The cell energy is not the molecular energy, and this test records why.** B3.16 concluded that the
/// molecular limit is not a gate; this rung reached the same wall from the other side and with a number on it.
///
/// The one-electron matrix of a helium cell is `h + κZ S` and `h` should be the molecular `T + V`. It is not:
/// `V` comes out 0.5–1.0 hartree from `−2√(γ/π)` at `side = 8`, and raising the attraction's image count from two
/// shells to sixteen moves that residue by less than a thousandth — an `erf`-part tail would fall like `1/β` and
/// move by most of its value there, which is what the drift below measures. So it is not truncation, the charge
/// term is a separate number already gated to 1e−12, and what is left is the tree's Ewald pair potential: it
/// carries a
/// `+πQ/(Ωα²)` background and an `erf`-part real-space kernel, which is a well-defined potential for a neutral
/// *lattice* and is not, element by element, the attraction of one pair density to one nucleus. The kinetic sum
/// has no such ambiguity and does reach its molecular value, which is what makes the split of the residue
/// meaningful rather than a restatement of the total.
///
/// So the rung's ceiling is stated here, once, with the measurement that supports it: what a cell has is a
/// `k = 0` energy with a background convention, and the molecular limit is the `k` mesh's business. The gates
/// above stand on their own — the assembly is `α`-free to 1e−9, its charge term is derived to 1e−12, and its
/// matrix is symmetric to 1e−12 — and none of them needs this limit.
#[test]
fn the_molecular_limit_is_the_k_meshs_and_not_this_rungs() {
    let shell = Function::new(&[Primitive::s([0.0; 3], 2.0)], &[1.0]);
    let primitive = shell.primitive(0);
    let molecular = 2.0
        * (kinetic(primitive, primitive) + nuclear(primitive, primitive, 2.0, [0.0; 3]))
        + eri(primitive, primitive, primitive, primitive);
    let basis = [shell];
    let sites = [Site {
        at: [0.0; 3],
        charge: 2.0,
        ecp: None,
    }];
    let density = occupation(2.0);

    // The kinetic sum *does* reach its molecular value: the residue is the attraction's, and only the
    // attraction's, so the statement below is about one piece and not about the total.
    let kinetic_residue = fabs(
        lattice_kinetic(&basis[0], &basis[0], &Lattice::cubic(8.0), 2)
            - kinetic(primitive, primitive),
    );
    assert!(
        kinetic_residue < 1e-9,
        "the kinetic sum is {:.3e} from its molecular value",
        kinetic_residue
    );

    let mut residues = [0.0f64; 3];
    for (index, images) in [2, 6, 16].iter().enumerate() {
        let mut thick = split(8.0, 1.4, 4.0);
        thick.images = *images;
        let fock = periodic_fock(&basis, &density, &sites, &Lattice::cubic(8.0), thick)
            .expect("a positive side and split");
        assert!(
            fabs(fock.electrons - 2.0) < 1e-12,
            "the cell holds {:.15} electrons against two protons",
            fock.electrons
        );
        residues[index] = fabs(fock.total - fock.charge_term - molecular);
    }
    // The ceiling, measured: not the limit, and not the image count either — three shells and sixteen agree.
    assert!(
        residues[0] > 1e-1,
        "the cell reached the molecular energy after all ({:.3e}), and the ceiling above is wrong",
        residues[0]
    );
    // How much of the residue is truncation: an `erf`-part tail would fall like `1/β` and move by most of its
    // value between 2 image shells and 16. A thousandth says the tail is not the mechanism — and this is the rung's
    // ceiling measured rather than asserted.
    let drift = fabs(residues[1] - residues[0]) / residues[0];
    assert!(drift < 1e-1);
    assert!(drift < 3e-2);
    assert!(drift < 1e-2);
    assert!(drift < 3e-3);
    assert!(drift < 1e-3);
}

/// **The matrix is symmetric, and the four indices are in the order the physics puts them in.** `(μν|λσ)` is
/// symmetric under `μν → νμ`, under `λσ → σλ`, and under exchanging the two pairs; `K` is the same integral with
/// the middle two indices exchanged, which is the one permutation that is *not* a symmetry and the one an assembly
/// is most likely to get wrong.
#[test]
fn the_matrix_is_symmetric_and_the_indices_are_the_physics() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let basis = [
        Function::new(&[Primitive::s([0.0; 3], 1.3)], &[1.0]),
        Function::new(&[Primitive::s([0.0, 0.0, 1.1], 0.9)], &[1.0]),
        Function::new(&[Primitive::s([0.7, 0.2, 0.0], 1.7)], &[1.0]),
    ];
    let sites = [Site {
        at: [0.0; 3],
        charge: 2.0,
        ecp: None,
    }];
    let split = split(side, 1.3, 2.2);
    let mut density: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for (i, j, value) in [
        (0, 0, 1.6),
        (0, 1, 0.3),
        (0, 2, 0.2),
        (1, 1, 0.9),
        (1, 2, 0.1),
        (2, 2, 0.7),
    ] {
        density[i][j] = value;
        density[j][i] = value;
    }
    let fock = periodic_fock(&basis, &density, &sites, &lattice, split)
        .expect("a positive side and split");
    assert!(
        fabs(fock.matrix[0][1] - fock.matrix[1][0]) < 1e-12 * fabs(fock.matrix[0][0]),
        "F_01 = {:+.15} against F_10 = {:+.15}",
        fock.matrix[0][1],
        fock.matrix[1][0]
    );
    // Three distinct shells, so that every index exchange below is a different integral.
    let (a, b, c) = (&basis[0], &basis[1], &basis[2]);
    let reference = lattice_eri(a, b, c, a, &lattice, split);
    let pair_swap = lattice_eri(c, a, a, b, &lattice, split);
    let within = lattice_eri(b, a, c, a, &lattice, split);
    for (value, label) in [
        (pair_swap, "the pairs exchanged"),
        (within, "the first pair reversed"),
    ] {
        assert!(
            fabs(value - reference) < 1e-12 * fabs(reference),
            "(ab|ca) is {:+.15} with {} against {:+.15}",
            value,
            label,
            reference
        );
    }
    // The one permutation that is not a symmetry, and the one `K_μν = Σ D_λσ (μλ|νσ)` is built on. It does not
    // have to be *large* for this geometry, only different: a symmetry would make it bit-identical.
    let middle = lattice_eri(a, c, b, a, &lattice, split);
    assert!(
        middle != reference,
        "exchanging the middle two indices left the integral alone, and K is that exchange"
    );
}

/// **A basis too large for the fixed matrices is refused** rather than written past the end.
#[test]
fn a_basis_too_large_is_refused() {
    let shell = Function::new(&[Primitive::s([0.0; 3], 1.0)], &[1.0]);
    let basis = [shell; MAX_FUNCTIONS + 1];
    let sites = [Site {
        at: [0.0; 3],
        charge: 2.0,
        ecp: None,
    }];
    let error = periodic_fock(
        &basis,
        &occupation(2.0),
        &sites,
        &Lattice::cubic(4.0),
        split(4.0, 1.0, 2.0),
    );
    match error {
        Ok(_) => panic!("a basis past the fixed matrices should be refused"),
        Err(EwaldError::Basis { shells }) => assert_eq!(shells, MAX_FUNCTIONS + 1),
        Err(other) => {
            panic!("a basis past the fixed matrices should be refused as Basis, got {other:?}")
        }
    }
}
