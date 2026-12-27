//! The Tamm–Dancoff (configuration-interaction singles) response of a closed-shell reference: the third
//! instrument of the molecular plan, the one the static polarisability is not.
//!
//! The other two instruments answer *how much* the surface prefers one geometry over another
//! (energy differences) and *how a small displacement springs back* (the differentiated Hessian). This one
//! answers what the plan calls the optical row: what frequencies the molecule absorbs at, and how hard. A
//! CIS singlet excitation is the sum over every promoted determinant — electron `i` moved to `a`, spin
//! adapted — diagonalised in that space, and the diagonal entries are exact: they are the same orbital
//! gaps and the same transformed two-electron integrals the ground state rode on. The claim the gates make
//! is the plan's claim — one Hamiltonian, three observables — and the comparison that finds an error is
//! against an independent program's own CIS at the same geometry and basis, never against this tree.
//!
//! What this is *not*: a correlation method (the excited state reads the ground-state orbitals and stops),
//! an open-shell route ([`triplet_tda`] is that instrument — spin-orbital, unadapted; a spin-polarised
//! reference is refused here rather than mis-read, which is the plan's required behaviour for an
//! unvalidated band), or a response propagator (the full RPA couples the de-excitation block; TDA drops it,
//! which costs accuracy and buys a Hermitian problem the diagonaliser can be trusted with). Every gate
//! that pins this module says so in its row.
use crate::contraction::{moment_matrix, Function, PolarizedReference};
use crate::gaussian_rhf::Reference;
use crate::rhf::{pair_index, MAX_FUNCTIONS};
use alloc::vec;
use alloc::vec::Vec;
use helicity_dmath::{fabs, fmin, sqrt};

/// One optical row: the vertical excitation energy above the reference's ground state, and the strength
/// with which the molecule absorbs it — the length-gauge oscillator strength `f = ⅔ ω |⟨0|r|n⟩|²`, the
/// quantity an absorption spectrum integrates to.
#[derive(Clone, Copy, Debug)]
pub struct Excitation {
    /// Ω, the CIS excitation energy in hartree.
    pub energy: f64,
    /// The transition dipole `⟨0|r|n⟩` in atomic units, one component per axis.
    pub dipole: [f64; 3],
    /// The length-gauge oscillator strength, dimensionless.
    pub oscillator_strength: f64,
}

/// The CIS singlet spectrum of a closed-shell reference: `nstates` lowest singlet excitations, ascending.
///
/// `basis_size` is the assembled basis the reference was solved in. The ground state must be closed-shell
/// RHF ([`Solution.occupied`](crate::gaussian_rhf::Solution) is the occupied count) and
/// [`Reference.eri`](crate::gaussian_rhf::Reference) the packed AO tensor it was solved with. The matrix
/// entries are built once in the MO basis — `A_ia,jb = (εa − εi) δij δab + 2(ia|jb) − (ij|ab)`, the
/// spin-adapted singlet CIS Hamiltonian, the same matrix the comparator builds — and diagonalised by
/// cyclic Jacobi over a dynamic buffer, because the singles space of a 36-function surface (benzene:
/// 315×315) is far past the fixed [`MAX_FUNCTIONS`] square the rest of the tree diagonalises.
///
/// # Panics
///
/// If the reference carries no occupied orbital (nothing to excite from), no virtual (nowhere to excite
/// to), or the basis is larger than [`MAX_FUNCTIONS`].
pub fn singlet_tda(
    functions: &[Function],
    reference: &Reference,
    basis_size: usize,
    nstates: usize,
) -> Vec<Excitation> {
    let n = basis_size;
    assert!((1..=MAX_FUNCTIONS).contains(&n), "basis size {}", n);
    assert_eq!(
        functions.len(),
        n,
        "the functions and the reference disagree"
    );
    assert!(
        !reference.spin_polarized,
        "the singlet TDA is a closed-shell instrument: an open-shell reference has no spin-adapted \
         single-excitation space, and its reference carries the alpha columns only — refusing, not \
         mis-reading"
    );
    let occupied = reference.solution.occupied;
    assert!(occupied >= 1, "nothing to excite from");
    let virtuals = n - occupied;
    assert!(virtuals >= 1, "nowhere to excite to");
    let singles = occupied * virtuals;
    let c = &reference.coefficients;
    let eps = &reference.solution.eigenvalues;

    // The four-index transform, the direct way: expand the packed AO tensor once (the surfaces this
    // module serves run to benzene's sixty-six, where the full `n⁴` box is 151 MB — one Box, allocated
    // once and dropped with the spectrum), then drive each MO index in with its own pass. Four passes
    // of `n⁵` flops — seconds — is the honest price of writing the transform once instead of
    // half-transforming the packed pair layout four different ways.
    let eri = &reference.eri;
    // `zeroed_box`, not `Box::new([0.0; …])`: at the sixty-six-function bound the array literal is a
    // 151 MB stack temporary, and the stack is where test threads go to die. The zeros land on the heap
    // directly (all-zero is a valid array of `f64`).
    type FullEri = [[[[f64; MAX_FUNCTIONS]; MAX_FUNCTIONS]; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut full = crate::rhf::zeroed_box::<FullEri>();
    for mu in 0..n {
        for nu in 0..n {
            let p = pair_index(mu, nu);
            for lambda in 0..n {
                for sigma in 0..n {
                    full[mu][nu][lambda][sigma] = eri[p][pair_index(lambda, sigma)];
                }
            }
        }
    }
    // (iν|λσ)
    let mut t1 = crate::rhf::zeroed_box::<FullEri>();
    for i in 0..occupied {
        for nu in 0..n {
            for lambda in 0..n {
                for sigma in 0..n {
                    let mut acc = 0.0;
                    for (mu, row) in c.iter().enumerate().take(n) {
                        acc += row[i] * full[mu][nu][lambda][sigma];
                    }
                    t1[i][nu][lambda][sigma] = acc;
                }
            }
        }
    }
    // (ia|λσ)
    let mut t2 = crate::rhf::zeroed_box::<FullEri>();
    for i in 0..occupied {
        for a in 0..virtuals {
            let m = occupied + a;
            for lambda in 0..n {
                for sigma in 0..n {
                    let mut acc = 0.0;
                    for (nu, row) in c.iter().enumerate().take(n) {
                        acc += row[m] * t1[i][nu][lambda][sigma];
                    }
                    t2[i][a][lambda][sigma] = acc;
                }
            }
        }
    }
    // (ia|jσ)
    let mut t3 = crate::rhf::zeroed_box::<FullEri>();
    for i in 0..occupied {
        for a in 0..virtuals {
            for j in 0..occupied {
                for sigma in 0..n {
                    let mut acc = 0.0;
                    for (lambda, row) in c.iter().enumerate().take(n) {
                        acc += row[j] * t2[i][a][lambda][sigma];
                    }
                    t3[i][a][j][sigma] = acc;
                }
            }
        }
    }
    // (ia|jb), the only blocks the CIS matrix reads.
    let mut mo = vec![0.0; singles * singles];
    let at = |i: usize, a: usize, j: usize, b: usize| {
        (i * virtuals + a) * occupied * virtuals + j * virtuals + b
    };
    for i in 0..occupied {
        for a in 0..virtuals {
            for j in 0..occupied {
                for b in 0..virtuals {
                    let mut acc = 0.0;
                    for (sigma, row) in c.iter().enumerate().take(n) {
                        acc += row[occupied + b] * t3[i][a][j][sigma];
                    }
                    mo[at(i, a, j, b)] = acc;
                }
            }
        }
    }
    // (ij|ab) — the occupied-pair/virtual-pair class the singlet exchange subtracts. It is *not*
    // readable off `mo`, which only ever holds (ia|jb): with one occupied and one virtual orbital
    // (H₂!) every class lands on the same array slot and the distinction is invisible there — a
    // general system exposes it. The transform reuses the half-turned (iν|λσ) and drives the three
    // remaining MO indices in, with n-sized scratch instead of a fourth full box.
    let mut exch = vec![0.0; occupied * occupied * virtuals * virtuals];
    let exch_at = |i: usize, j: usize, a: usize, b: usize| {
        (i * occupied + j) * virtuals * virtuals + a * virtuals + b
    };
    // (iν|a σ): slot 3 into the virtuals, kept flat — occupied × n × virtuals × n.
    let mut half = vec![0.0f64; occupied * n * virtuals * n];
    let half_at =
        |i: usize, nu: usize, a: usize, sigma: usize| ((i * n + nu) * virtuals + a) * n + sigma;
    for i in 0..occupied {
        for nu in 0..n {
            for a in 0..virtuals {
                for sigma in 0..n {
                    let mut acc = 0.0;
                    for (lambda, row) in c.iter().enumerate().take(n) {
                        acc += t1[i][nu][lambda][sigma] * row[occupied + a];
                    }
                    half[half_at(i, nu, a, sigma)] = acc;
                }
            }
        }
    }
    for i in 0..occupied {
        for j in 0..occupied {
            for a in 0..virtuals {
                for b in 0..virtuals {
                    let mut acc = 0.0;
                    for (nu, row) in c.iter().enumerate().take(n) {
                        let mut inner = 0.0;
                        for (sigma, row) in c.iter().enumerate().take(n) {
                            inner += half[half_at(i, nu, a, sigma)] * row[occupied + b];
                        }
                        acc += row[j] * inner;
                    }
                    exch[exch_at(i, j, a, b)] = acc;
                }
            }
        }
    }
    drop(half);
    drop(t3);
    drop(t2);
    drop(t1);
    drop(full);

    // The CIS matrix: `A_ia,jb = (εa − εi) δij δab + 2(ia|jb) − (ij|ab)` — the orbital gap on the
    // diagonal, the singlet-adapted Coulomb between the two promotions, and the exchange integral
    // over the *occupied pair* and *virtual pair* subtracted once. The exchange class is (ij|ab),
    // not (ib|ja): the spin-adapted singlet coupling ⟨S_ia|V|S_jb⟩ reduces to 2(ia|jb) − (ij|ab)
    // by Slater–Condon on the two-determinant pieces (H₂/sto-3g's single ¹Σu state is exactly
    // ⟨S|Ĥ|S⟩ − E_HF = gap + 2(σgσu|σgσu) − (σgσg|σuσu), which pins the class unambiguously).
    // The gaps come from the ground state's own eigenvalues, which is exactly what "same
    // Hamiltonian" means.
    let mut matrix = vec![0.0; singles * singles];
    for i in 0..occupied {
        for a in 0..virtuals {
            let row = i * virtuals + a;
            for j in 0..occupied {
                for b in 0..virtuals {
                    let column = j * virtuals + b;
                    let gap = if i == j && a == b {
                        eps[occupied + a] - eps[i]
                    } else {
                        0.0
                    };
                    matrix[row * singles + column] =
                        gap + 2.0 * mo[at(i, a, j, b)] - exch[exch_at(i, j, a, b)];
                }
            }
        }
    }
    let _ = &matrix;
    drop(mo);

    // Diagonalise. The cyclic Jacobi here is the tree's own (`jacobi` in `rhf`) with dynamic storage;
    // the eigenvectors arrive as columns in the same `(i, a)` order the matrix was built in, sorted
    // ascending with their eigenvalues — the tree's convention, so amplitudes read the same way everywhere.
    let (eigenvalues, columns) = diagonalise(&mut matrix, singles);

    // Transition dipoles. The AO moment matrix is transformed once per axis into the occ–virt block; the
    // CIS singlet's transition dipole carries a √2 because the spin-adapted promotion is two determinants.
    // `fmin` rather than `.min()`: the latter is a host method and rule 1 does not care that it is an integer.
    let take = fmin(nstates as f64, singles as f64) as usize;
    let mut excitations = Vec::with_capacity(take);
    for state in 0..take {
        let mut dipole = [0.0; 3];
        for (axis, component) in dipole.iter_mut().enumerate() {
            let d = moment_matrix(functions, axis);
            let mut mo_dipole = vec![0.0; occupied * virtuals];
            for i in 0..occupied {
                for a in 0..virtuals {
                    let m = occupied + a;
                    let mut acc = 0.0;
                    for (mu, row_i) in c.iter().enumerate().take(n) {
                        for (nu, row_m) in c.iter().enumerate().take(n) {
                            acc += row_i[i] * row_m[m] * d[mu][nu];
                        }
                    }
                    mo_dipole[i * virtuals + a] = acc;
                }
            }
            let mut acc = 0.0;
            for contribution in 0..singles {
                acc += columns[contribution * singles + state] * mo_dipole[contribution];
            }
            *component = core::f64::consts::SQRT_2 * acc;
        }
        let energy = eigenvalues[state];
        let strength = dipole[0] * dipole[0] + dipole[1] * dipole[1] + dipole[2] * dipole[2];
        excitations.push(Excitation {
            energy,
            dipole,
            oscillator_strength: 2.0 / 3.0 * energy * strength,
        });
    }
    excitations
}

/// The Tamm–Dancoff spectrum of a spin-polarised reference, in the spin-orbital singles space: every
/// `α→α` and `β→β` promotion of the unrestricted walk, diagonalised together.
///
/// [`singlet_tda`] is spin-adapted to a closed shell; an open-shell reference has no such adaptation, and
/// the honest space is the determinants themselves. The matrix elements are the spin-orbital ones,
/// written here in chemists' spatial integrals `(pq|rs)` with per-spin molecular orbitals:
///
/// `A_{iσaσ, jτbτ} = δστδijδab (εaσ − εiσ) + (iσ aσ | jτ bτ) − δστ (iσ jσ | aσ bσ)`
///
/// — the orbital gap, the Coulomb coupling between the two promotions (present across spins), and the
/// exchange subtraction within a spin. Both spin blocks are needed: a β promotion couples to an α one
/// through the Coulomb term alone, and dropping it (or the exchange) is a different, wrong matrix that
/// happens to share the diagonal. That this is the comparator's matrix is not asserted from the algebra
/// above but pinned: the O₂ gate's eigenvalues agree with PySCF's UHF-TDA to its solver tolerance in both
/// production bases, which is what licenses the index order.
///
/// Spin honesty, stated once: the space conserves Ms, so for a triplet ground term (nα − nβ = 2, O₂'s
/// ³Σg⁻) every state in it has Ms = 1 and S ≥ 1 — the triplet manifold and its spin-contaminated company,
/// unseparated. The dipole-allowed member (for O₂, the B ³Σu⁻ system: one bright root, μ along the axis,
/// `f` two orders above its dark neighbours) is identified by its oscillator strength, not by a label the
/// untadapted space cannot honestly print. Null modes — promotions between the degenerate open-shell
/// partners that merely relabel determinants at zero energy cost — sit at the bottom of the spectrum with
/// `f ≈ 0` and are dropped (`E < 1e-3` Ha and `f < 1e-6`); a genuine low excitation has neither property.
///
/// The basis is capped at forty functions: three `n⁴` spin-pair tensors plus the Jacobi diagonalisation
/// are heap, and past forty they are someone else's problem first.
///
/// # Panics
///
/// If the basis is over the cap, a spin channel has no occupied or no virtual orbital, or the singles
/// space exceeds two thousand determinants.
pub fn triplet_tda(
    functions: &[Function],
    polarized: &PolarizedReference,
    basis_size: usize,
    nstates: usize,
) -> Vec<Excitation> {
    let n = basis_size;
    assert!(
        (1..=40).contains(&n),
        "triplet TDA basis cap: {n} functions"
    );
    assert_eq!(
        functions.len(),
        n,
        "the functions and the reference disagree"
    );
    let (na, nb) = (polarized.n_alpha, polarized.n_beta);
    assert!(
        na >= 1 && nb >= 1,
        "both spin channels need an electron to excite"
    );
    assert!(na < n && nb < n, "each spin channel needs a virtual");
    let reference = &polarized.reference;
    let ca = &reference.coefficients;
    let cb = &polarized.beta_coefficients;
    let eps = |spin: usize, mo: usize| -> f64 {
        if spin == 0 {
            reference.solution.eigenvalues[mo]
        } else {
            polarized.beta_eigenvalues[mo]
        }
    };

    // The packed AO tensor, expanded once into a flat n⁴ box (heap: at the cap this is 20 MB).
    let eri = &reference.eri;
    let mut flat = vec![0.0; n * n * n * n];
    for mu in 0..n {
        for nu in 0..n {
            let p = pair_index(mu, nu);
            for lambda in 0..n {
                for sigma in 0..n {
                    flat[((mu * n + nu) * n + lambda) * n + sigma] =
                        eri[p][pair_index(lambda, sigma)];
                }
            }
        }
    }
    // One spin-pair MO tensor: four successive contractions of the AO box, slot order (p q | r s).
    let transform4 = |c1: &crate::rhf::Matrix,
                      c2: &crate::rhf::Matrix,
                      c3: &crate::rhf::Matrix,
                      c4: &crate::rhf::Matrix|
     -> Vec<f64> {
        let mut t = flat.clone();
        // Slot 1: (μ ν λ σ) → (p ν λ σ).
        let mut out = vec![0.0; n * n * n * n];
        for p in 0..n {
            for nu in 0..n {
                for lambda in 0..n {
                    for sigma in 0..n {
                        let mut acc = 0.0;
                        for mu in 0..n {
                            acc += c1[mu][p] * t[((mu * n + nu) * n + lambda) * n + sigma];
                        }
                        out[((p * n + nu) * n + lambda) * n + sigma] = acc;
                    }
                }
            }
        }
        t = out;
        // Slot 2: (p ν λ σ) → (p q λ σ).
        out = vec![0.0; n * n * n * n];
        for p in 0..n {
            for q in 0..n {
                for lambda in 0..n {
                    for sigma in 0..n {
                        let mut acc = 0.0;
                        for nu in 0..n {
                            acc += c2[nu][q] * t[((p * n + nu) * n + lambda) * n + sigma];
                        }
                        out[((p * n + q) * n + lambda) * n + sigma] = acc;
                    }
                }
            }
        }
        t = out;
        // Slot 3: (p q λ σ) → (p q r σ).
        out = vec![0.0; n * n * n * n];
        for p in 0..n {
            for q in 0..n {
                for r in 0..n {
                    for sigma in 0..n {
                        let mut acc = 0.0;
                        for lambda in 0..n {
                            acc += c3[lambda][r] * t[((p * n + q) * n + lambda) * n + sigma];
                        }
                        out[((p * n + q) * n + r) * n + sigma] = acc;
                    }
                }
            }
        }
        t = out;
        // Slot 4: (p q r σ) → (p q r s). ERI symmetry makes this the same pass again.
        out = vec![0.0; n * n * n * n];
        for p in 0..n {
            for q in 0..n {
                for r in 0..n {
                    for s in 0..n {
                        let mut acc = 0.0;
                        for sigma in 0..n {
                            acc += c4[sigma][s] * t[((p * n + q) * n + r) * n + sigma];
                        }
                        out[((p * n + q) * n + r) * n + s] = acc;
                    }
                }
            }
        }
        out
    };
    let taa = transform4(ca, ca, ca, ca);
    let tab = transform4(ca, ca, cb, cb);
    let tbb = transform4(cb, cb, cb, cb);
    drop(flat);
    let at = |tensor: &[f64], p: usize, q: usize, r: usize, s: usize| -> f64 {
        tensor[((p * n + q) * n + r) * n + s]
    };
    // Coulomb (iσ aσ | jτ bτ); the β–α block by pair swap from α–β.
    let coulomb = |spin_i: usize, spin_j: usize, i: usize, a: usize, j: usize, b: usize| -> f64 {
        match (spin_i, spin_j) {
            (0, 0) => at(&taa, i, a, j, b),
            (0, 1) => at(&tab, i, a, j, b),
            (1, 1) => at(&tbb, i, a, j, b),
            _ => at(&tab, j, b, i, a),
        }
    };
    // Exchange (iσ jσ | aσ bσ), same spin only.
    let exchange = |spin: usize, i: usize, j: usize, a: usize, b: usize| -> f64 {
        if spin == 0 {
            at(&taa, i, j, a, b)
        } else {
            at(&tbb, i, j, a, b)
        }
    };

    // The singles list: (spin, occupied index, virtual index), absolute MO numbering.
    let mut singles_list: Vec<(usize, usize, usize)> = Vec::new();
    for i in 0..na {
        for a in na..n {
            singles_list.push((0, i, a));
        }
    }
    for i in 0..nb {
        for a in nb..n {
            singles_list.push((1, i, a));
        }
    }
    let m = singles_list.len();
    assert!(m <= 2048, "singles space {m} over the Jacobi budget");

    let mut matrix = vec![0.0; m * m];
    for (x, &(sx, i, a)) in singles_list.iter().enumerate() {
        for (y, &(sy, j, b)) in singles_list.iter().enumerate() {
            let mut value = coulomb(sx, sy, i, a, j, b);
            if sx == sy {
                value -= exchange(sx, i, j, a, b);
                if i == j && a == b {
                    value += eps(sx, a) - eps(sx, i);
                }
            }
            matrix[x * m + y] = value;
        }
    }
    // The analytic matrix is symmetric; the accumulated sums are not bit-for-bit. Average the
    // disagreement away rather than letting Jacobi diagonalise one triangle's rounding.
    for x in 0..m {
        for y in (x + 1)..m {
            let mean = 0.5 * (matrix[x * m + y] + matrix[y * m + x]);
            matrix[x * m + y] = mean;
            matrix[y * m + x] = mean;
        }
    }
    let (eigenvalues, columns) = diagonalise(&mut matrix, m);

    // Transition dipoles per spin channel (no √2: these are determinant promotions, unadapted).
    let mut mo_dipoles: Vec<Vec<f64>> = Vec::with_capacity(3);
    for axis in 0..3 {
        let d = moment_matrix(functions, axis);
        let mut block = vec![0.0; m];
        for (x, &(spin, i, a)) in singles_list.iter().enumerate() {
            let c = if spin == 0 { ca } else { cb };
            let mut acc = 0.0;
            for mu in 0..n {
                for nu in 0..n {
                    acc += c[mu][i] * c[nu][a] * d[mu][nu];
                }
            }
            block[x] = acc;
        }
        mo_dipoles.push(block);
    }

    let mut excitations = Vec::with_capacity(nstates);
    for state in 0..m {
        if excitations.len() >= nstates {
            break;
        }
        let energy = eigenvalues[state];
        let mut dipole = [0.0; 3];
        for axis in 0..3 {
            let mut acc = 0.0;
            for x in 0..m {
                acc += columns[x * m + state] * mo_dipoles[axis][x];
            }
            dipole[axis] = acc;
        }
        let strength = dipole[0] * dipole[0] + dipole[1] * dipole[1] + dipole[2] * dipole[2];
        let oscillator_strength = 2.0 / 3.0 * energy * strength;
        // Null modes of the open-shell singles space: zero-cost determinant relabellings with
        // no dipole. A real low excitation is neither at zero energy nor dark.
        if energy < 1e-3 && fabs(oscillator_strength) < 1e-6 {
            continue;
        }
        excitations.push(Excitation {
            energy,
            dipole,
            oscillator_strength,
        });
    }
    excitations
}

/// The diagonal frequency-dependent polarisability from a TDA singlet ladder:
/// `α_aa(ω) = Σₙ 2 Ωₙ |μ_aa(n)|² / (Ωₙ² − ω²)` — the sum over the states this module just printed,
/// continued in the photon frequency. It is the exact response *inside* the TDA single-excitation space at
/// the reference's geometry, length gauge — and only inside it: the ladder is truncated to the states the
/// caller asked to see (the rest of the sum is above the pinned window), no orbital relaxation is included
/// (the finite-field route's response is a different, larger object), and the poles are exactly the pinned
/// singlet energies, so a caller wanting absorption should read [`Excitation`] directly — this is
/// refraction's instrument. What the function is for is the *window*: the shape of α between the poles,
/// which is where refraction lives.
///
/// Below the first pole the curve is positive and rises monotonically toward the nearest resonance; above
/// it the sign tracks the enclosing pole structure. `ω` is in hartree and must not sit on a pole.
pub fn dynamic_polarizability(states: &[Excitation], omega: f64) -> [f64; 3] {
    let mut out = [0.0; 3];
    for state in states {
        let denominator = state.energy * state.energy - omega * omega;
        for (axis, component) in out.iter_mut().enumerate() {
            *component +=
                2.0 * state.energy * state.dipole[axis] * state.dipole[axis] / denominator;
        }
    }
    out
}

/// Cyclic Jacobi over a dynamic square, `a` row-major and destroyed, eigenvectors returned as columns.
/// The fixed-size [`jacobi`](crate::rhf::jacobi) is the same algorithm at `MAX_FUNCTIONS`; the singles
/// space outgrows that square, so this one exists. Ascending eigenvalues, columns carried with them.
pub(crate) fn diagonalise(a: &mut [f64], n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut vectors = vec![0.0; n * n];
    for (index, slot) in vectors.iter_mut().enumerate() {
        *slot = if index % (n + 1) == 0 { 1.0 } else { 0.0 };
    }
    let at = |row: usize, column: usize| row * n + column;
    let mut eigenvalues: Vec<f64> = (0..n).map(|i| a[at(i, i)]).collect();
    for _sweep in 0..100 {
        let mut off = 0.0;
        for row in 0..n {
            for column in row + 1..n {
                off += a[at(row, column)] * a[at(row, column)];
            }
        }
        if sqrt(off) < 1e-16 {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                let apq = a[at(p, q)];
                if fabs(apq) < 1e-18 {
                    continue;
                }
                let app = a[at(p, p)];
                let aqq = a[at(q, q)];
                let theta = (aqq - app) / (2.0 * apq);
                let tangent = if theta >= 0.0 {
                    1.0 / (theta + sqrt(theta * theta + 1.0))
                } else {
                    1.0 / (theta - sqrt(theta * theta + 1.0))
                };
                let cosine = 1.0 / sqrt(tangent * tangent + 1.0);
                let sine = tangent * cosine;
                for k in 0..n {
                    let akp = a[at(k, p)];
                    let akq = a[at(k, q)];
                    a[at(k, p)] = cosine * akp - sine * akq;
                    a[at(k, q)] = sine * akp + cosine * akq;
                }
                for k in 0..n {
                    let apk = a[at(p, k)];
                    let aqk = a[at(q, k)];
                    a[at(p, k)] = cosine * apk - sine * aqk;
                    a[at(q, k)] = sine * apk + cosine * aqk;
                }
                for k in 0..n {
                    let vkp = vectors[at(k, p)];
                    let vkq = vectors[at(k, q)];
                    vectors[at(k, p)] = cosine * vkp - sine * vkq;
                    vectors[at(k, q)] = sine * vkp + cosine * vkq;
                }
                // The rotated diagonal: with the column pass `p' = c·p − s·q`, `q' = s·p + c·q`,
                // the new (p,p) is c²·app − 2sc·apq + s²·aqq and the new (q,q) is its mirror.
                // The expanded form must match the fixed-size `jacobi`'s `app − t·apq` exactly —
                // swapping the cross-term signs silently degrades every eigenvalue (trace kept,
                // splitting wrong), which H₂'s ¹Σu pair caught.
                eigenvalues[p] =
                    cosine * cosine * app - 2.0 * sine * cosine * apq + sine * sine * aqq;
                eigenvalues[q] =
                    sine * sine * app + 2.0 * sine * cosine * apq + cosine * cosine * aqq;
                a[at(p, p)] = eigenvalues[p];
                a[at(q, q)] = eigenvalues[q];
                a[at(p, q)] = 0.0;
                a[at(q, p)] = 0.0;
            }
        }
    }
    // Ascending sort, columns carried with their eigenvalues.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|left, right| {
        eigenvalues[*left]
            .partial_cmp(&eigenvalues[*right])
            .unwrap_or(core::cmp::Ordering::Equal)
    });
    let mut sorted = Vec::with_capacity(n);
    let mut columns = vec![0.0; n * n];
    for (new, old) in order.iter().enumerate() {
        sorted.push(eigenvalues[*old]);
        for row in 0..n {
            columns[row * n + new] = vectors[at(row, *old)];
        }
    }
    (sorted, columns)
}
