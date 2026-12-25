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
//! a triplets route (the pinning comparator requests singlets; an open-shell reference has no spin-adapted
//! answer here and is refused — a typed refusal, which is the plan's required behaviour for an unvalidated
//! band, not a gap), or a response propagator (the full RPA couples the de-excitation block; TDA drops it,
//! which costs accuracy and buys a Hermitian problem the diagonaliser can be trusted with). Every gate
//! that pins this module says so in its row.
use crate::contraction::moment_matrix;
use crate::contraction::Function;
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
fn diagonalise(a: &mut [f64], n: usize) -> (Vec<f64>, Vec<f64>) {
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
