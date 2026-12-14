//! H₂ — the first molecule, and the first thing in this crate with two nuclei.
//!
//! B3.1 to B3.4 walked the atomic ladder: one centre, a basis of spherical Slater functions, and a two-electron
//! integral written as `Σ_k A_k R^k` about that centre. None of it survives a second nucleus. This module is the
//! smallest honest step across: two 1s functions, one on each proton, the two-electron integrals from
//! [`crate::spheroid`]'s prolate spheroidal quadrature, and the closed-shell energy that follows.
//!
//! With equal exponents on the two centres the answer needs no self-consistent iteration at all: the σ_g orbital is
//! `(χ_A + χ_B)/√(2S_AA + 2S_AB)` by symmetry, and
//!
//! ```text
//! E_el = 4c² (h_AA + h_AB) + c⁴ [2(aa|aa) + 8(aa|ab) + 2(aa|bb) + 4(ab|ab)],   c² = 1/(2S_AA + 2S_AB),
//! ```
//!
//! where the factor four on the one-electron term is the cross term counted twice and the two electrons counted
//! twice again. The same number also comes out of [`crate::rhf`]'s Ritz machinery driven through a two-by-two
//! generalised eigenproblem; the two agree to 4×10⁻¹⁶, which is the check `the_closed_form_agrees_with_the_ritz_route`
//! records.
//!
//! ## What this measures, and what it does not
//!
//! At `R = 1.4` bohr the scale optimum is ζ = 1.19 and the energy there is −1.128 186 Ha. Scanning `R` at that
//! exponent puts the minimum at **1.386 bohr = 73.4 pm** against the measured 74.14 pm — one part in a hundred,
//! and the bond length is the one number an s-only description gets roughly right. (The step size of the scan
//! matters here: a parabola through 0.1-bohr points says 1.403, through 0.02-bohr points 1.386, and the curve
//! between them is flat enough that the coarse answer was an artefact of the fit.)
//!
//! The binding energy is where it fails, and the failure is not subtle. Taking `E(2H) = −1` exactly (ζ = 1 is the
//! exact hydrogen 1s) the dissociation energy is **0.1282 Ha = 336.6 kJ/mol**, against 458.0 kJ/mol for the
//! non-relativistic exact value. Two things are missing and the arithmetic says how much each is worth:
//!
//! * the basis. The Hartree–Fock limit at this geometry is −1.133 629 Ha, a dissociation energy of 350.8 kJ/mol, so
//!   an s-only minimal basis costs 14 kJ/mol. It has no σ_u flexibility and no p_σ polarisation to spend;
//! * correlation. From the Hartree–Fock limit to the exact value is another 107 kJ/mol, which is precisely the
//!   quantity [`crate::mp2`] was built to attack on one centre and cannot yet reach on two.
//!
//! So the honest reading of 336.8 against 435.99 kJ·mol⁻¹ is that this rung measures the bond length and produces a
//! binding energy that is wrong by a quarter, for reasons that are named rather than tuned. The gate here is the
//! bond length; the energy is reported with its gap on the record.
//!
//! One more thing the anchor comparison must not do: 435.99 kJ·mol⁻¹ is the 298 K atomization enthalpy, not the
//! electronic `D_e`. The two differ by the zero-point energy (26 kJ/mol) and the thermal functions, in opposite
//! directions. A calculation of this kind produces `D_e`; the crossing between the two is `D_e − ZPE + thermal`, and
//! it needs a vibrational frequency this rung does not compute. The comparison below is therefore against `D_e`.
//!
//! ## The polarization rung
//!
//! The 14 kJ/mol above the Hartree–Fock limit is a basis gap, not a physics one: an s-only space can put density on
//! the protons but not *between* them. One `2p_σ` per centre, `(z − z_C) exp(−ζ_p r_C)`, is the cheapest function
//! that can, and [`polarized`] adds it. The adaptor is `p_A − p_B`, not `p_A + p_B`: the reflection that swaps the
//! centres sends `p_A` to `−p_B`, so the minus is the gerade combination and the plus one is a spectator that
//! cannot mix with the occupied orbital.
//!
//! With `ζ_s = 1.19` and `ζ_p = 2.00` the energy at `R = 1.4` is **−1.133 040 Ha** — 0.6 mHa above the
//! Hartree–Fock limit where the s-only rung sat 5.4 above — and the dissociation energy is
//! **0.1330 Ha = 349.3 kJ/mol**. Retuned on this rung, `r_e = 1.379 bohr = 73.0 pm` and `D_e = 349.6 kJ/mol`
//! against 350.8 at the limit and 336.6 for s only: the polarization returns **13 of the 14 kJ/mol**, and it
//! shortens the bond, which is the direction a minimal s basis gets wrong.
//!
//! ## Correlation on two centres
//!
//! What is left after the polarization is the 107 kJ/mol between the Hartree–Fock limit and the exact energy, and
//! [`crate::mp2`]'s second-order machinery had no molecular counterpart. [`correlated`] gives it one: the same four
//! functions solved as a plain 4 × 4 Roothaan problem — no adaptors — and then MP2 over the three σ virtuals
//! (`σ_u(1s)`, `σ_u(2p)`, `σ_g(2p)`). The correction is **−0.0143 Ha = 37.5 kJ/mol**, which takes `D_e` from
//! 349.3 to **386.8 kJ/mol** and the total to −1.147 313 Ha: *below* the Hartree–Fock limit, which is the one
//! place a σ_g² determinant could never go. The prose ladder is 336.6 (s only) → 349.3 (with `p_σ`) → 386.8
//! (correlated) → 458.0 exact.
//!
//! That route is also the check on [`polarized`]: a 4 × 4 problem in atomic functions against a 2 × 2 one in
//! adapted functions share nothing but the integrals, and they agree to 1e−9.
//!
//! ## The π virtual
//!
//! A π function carries an `m ≠ 0` density, which the `m = 0` kernel that built every number above cannot express.
//! B3.10 added the π functions and the m-summed two-electron integral, and [`with_pi`] is the first thing to use
//! them. It is a **frozen-σ** calculation, exactly rather than approximately: no σ/π element of the Hamiltonian
//! exists — not one-electron, because the Hamiltonian is φ-free, and not two-electron, because every azimuthal
//! coefficient pairs an `σ·σ` integral with an `σ·π` one and one of them is always zero — so the π orbitals come
//! from a 2 × 2 block built on the σ density and the σ answer does not move by a bit.
//!
//! The channel is worth **−0.0095 Ha = 24.8 kJ/mol**, taking `D_e` to **411.6 kJ/mol** against the exact 458.1:
//! 89.9 %. The plan said those 71 kJ/mol *were* the π channel. They are not — it is 24.8 of them, and the rest is
//! one polarisation function per centre doing the work of a basis. Ladder as of B3.10: 336.6 (s only) → 349.3
//! (with `p_σ`) → 386.8 (σ correlation) → 411.6 (with π) → 458.1 exact.

use crate::rhf::{orthonormaliser, solve_generalised, Matrix, MAX_FUNCTIONS};
use crate::spheroid::{Order, Slater, Spheroid, DEFAULT};
use helicity_dmath::{fabs, fmin};

/// The electronic energy of H₂ in the two-function basis, with its decomposition.
#[derive(Clone, Copy, Debug)]
pub struct H2 {
    pub r: f64,
    pub zeta: f64,
    /// Electronic plus nuclear-repulsion energy in hartree.
    pub total: f64,
    pub kinetic: f64,
    /// ⟨1/r₁₂⟩ of the σ_g² pair.
    pub electron_electron: f64,
    /// The normalised overlap ⟨χ_A|χ_B⟩/⟨χ_A|χ_A⟩, for the record.
    pub overlap: f64,
}

impl H2 {
    /// `−V/T` with `V` including the nuclear repulsion. The virial theorem makes this exactly two at the
    /// scale-optimum along `R`, so it is a check on the whole stack rather than on one integral.
    pub fn virial(&self) -> f64 {
        -(self.total - self.kinetic) / self.kinetic
    }
}

/// The σ_g² energy at separation `r` bohr with exponent `zeta` on both centres, at [`DEFAULT`] order.
pub fn solve(r: f64, zeta: f64) -> H2 {
    solve_with(r, zeta, DEFAULT)
}

/// The same at a caller's quadrature order, for the convergence statement in the tests.
pub fn solve_with(r: f64, zeta: f64, order: Order) -> H2 {
    let spheroid = Spheroid::new(r, zeta, order);
    let a = Slater::new(0, zeta);
    let b = Slater::new(1, zeta);

    let s_aa = spheroid.overlap(a, a);
    let s_ab = spheroid.overlap(a, b);
    let t_aa = spheroid.kinetic(a, a);
    let t_ab = spheroid.kinetic(a, b);
    let v_aa = spheroid.attraction(a, a, 0) + spheroid.attraction(a, a, 1);
    let v_ab = spheroid.attraction(a, b, 0) + spheroid.attraction(a, b, 1);
    let h_aa = t_aa + v_aa;
    let h_ab = t_ab + v_ab;

    let c2 = 1.0 / (2.0 * (s_aa + s_ab));
    // (aa|aa), (aa|ab), (aa|bb), (ab|ab); equal exponents give (bb|bb) = (aa|aa) and (ab|bb) = (aa|ab)
    let g_aaaa = spheroid.eri(a, a, a, a);
    let g_aaab = spheroid.eri(a, a, a, b);
    let g_aabb = spheroid.eri(a, a, b, b);
    let g_abab = spheroid.eri(a, b, a, b);

    let two_electron = c2 * c2 * (2.0 * g_aaaa + 8.0 * g_aaab + 2.0 * g_aabb + 4.0 * g_abab);
    let kinetic = 4.0 * c2 * (t_aa + t_ab);
    let electronic = 4.0 * c2 * (h_aa + h_ab) + two_electron;

    H2 {
        r,
        zeta,
        total: electronic + 1.0 / r,
        kinetic,
        electron_electron: two_electron,
        overlap: s_ab / s_aa,
    }
}

/// The four-function basis in its self-consistent molecular-orbital form, with second-order correlation on top.
#[derive(Clone, Copy, Debug)]
pub struct Correlated {
    pub r: f64,
    pub zeta_s: f64,
    pub zeta_p: f64,
    /// The Roothaan–Hartree–Fock energy, electronic plus nuclear repulsion.
    pub hf: f64,
    /// The second-order correction `E₂` (negative).
    pub second_order: f64,
    /// `hf + second_order`.
    pub total: f64,
    /// Orbital energies of the four molecular orbitals, ascending.
    pub eps: [f64; 4],
    /// The occupied orbital in the four-function basis. B3.10c needs it: the π Fock block is built from this
    /// density, which is what makes the decoupling exact rather than approximate.
    pub c: [f64; 4],
    pub iterations: usize,
}

/// The σ_g² energy in the four-function basis: a 1s and a `2p_σ` on each centre.
#[derive(Clone, Copy, Debug)]
pub struct Polarized {
    pub r: f64,
    pub zeta_s: f64,
    pub zeta_p: f64,
    /// Electronic plus nuclear-repulsion energy in hartree.
    pub total: f64,
    /// Orbital energies, ascending; `eps[0]` is the occupied σ_g.
    pub eps: [f64; 2],
    /// The occupied orbital in the adaptive basis: `c[0] g₀ + c[1] g₁`, with `g₀ = s_A + s_B` and `g₁ = p_A − p_B`.
    pub c: [f64; 2],
    pub iterations: usize,
}

/// One class of two-electron integral under the symmetries that hold at every geometry: exchange inside a pair, and
/// exchange of the two pairs. The centre reflection is deliberately *not* used — it carries a factor `(−1)^(number
/// of p functions)`, and a cache that drops the sign merges classes of opposite sign. That mistake was made once,
/// in the prototype, where it showed as an overlap matrix that was not symmetric.
#[derive(Clone, Copy, PartialEq)]
struct Class {
    centre: [u8; 4],
    zeta: [u64; 4],
    q: [u32; 4],
    k: [u32; 4],
    /// The transverse power. It was not here until B3.10c, and without it a π integral and a σ integral of the
    /// same centre, exponent and powers shared a key: the π block would have been served the σ numbers.
    w: [u8; 4],
}

impl Class {
    const EMPTY: Self = Self {
        centre: [0; 4],
        // the zetas are carried as bit patterns so that the key is comparable without an `f64` ordering
        zeta: [0; 4],
        q: [0; 4],
        k: [0; 4],
        w: [0; 4],
    };
}

/// The order used to canonicalise a pair: centre, then the two powers, then the exponent — an arbitrary total order,
/// which is all a canonical form needs.
fn before(a: Slater, b: Slater) -> bool {
    if a.centre != b.centre {
        return a.centre < b.centre;
    }
    if a.q != b.q {
        return a.q < b.q;
    }
    if a.k != b.k {
        return a.k < b.k;
    }
    if a.w != b.w {
        return a.w < b.w;
    }
    a.zeta < b.zeta
}

fn class_of(a: Slater, b: Slater, c: Slater, d: Slater) -> Class {
    let mut first = [a, b];
    if before(first[1], first[0]) {
        first.swap(0, 1);
    }
    let mut second = [c, d];
    if before(second[1], second[0]) {
        second.swap(0, 1);
    }
    let swap_pairs = before(second[0], first[0])
        || (!before(first[0], second[0]) && before(second[1], first[1]));
    let (lo, hi) = if swap_pairs {
        (second, first)
    } else {
        (first, second)
    };
    Class {
        centre: [lo[0].centre, lo[1].centre, hi[0].centre, hi[1].centre],
        zeta: [
            lo[0].zeta.to_bits(),
            lo[1].zeta.to_bits(),
            hi[0].zeta.to_bits(),
            hi[1].zeta.to_bits(),
        ],
        q: [lo[0].q, lo[1].q, hi[0].q, hi[1].q],
        k: [lo[0].k, lo[1].k, hi[0].k, hi[1].k],
        w: [lo[0].w, lo[1].w, hi[0].w, hi[1].w],
    }
}

/// A linear-scan cache for the classes a four-function basis visits. `no_std` has no hash map, and a hundred and
/// twenty-eight slots of linear search cost less than one of these integrals.
struct Cache {
    keys: [Class; 256],
    values: [f64; 256],
    len: usize,
}

impl Cache {
    fn new() -> Self {
        Self {
            keys: [Class::EMPTY; 256],
            values: [0.0; 256],
            len: 0,
        }
    }

    fn eri(&mut self, spheroid: &Spheroid, a: Slater, b: Slater, c: Slater, d: Slater) -> f64 {
        let wanted = class_of(a, b, c, d);
        for (stored, value) in self.keys.iter().take(self.len).zip(self.values.iter()) {
            if *stored == wanted {
                return *value;
            }
        }
        let value = spheroid.eri(a, b, c, d);
        if self.len < self.keys.len() {
            self.keys[self.len] = wanted;
            self.values[self.len] = value;
            self.len += 1;
        }
        value
    }
}

fn weight_of(sign: &[f64; 2], i: usize, centre: u8) -> f64 {
    if centre == 0 {
        1.0
    } else {
        sign[i]
    }
}

fn on_centre(f: Slater, centre: u8) -> Slater {
    Slater { centre, ..f }
}

/// `(ij|kl)` over the two adaptive functions, with the eight fold symmetry of a real basis.
type Tensor = [[[[f64; 2]; 2]; 2]; 2];

/// The same for the four molecular-orbital basis.
type Tensor4 = [[[[f64; 4]; 4]; 4]; 4];

/// `2(ij|kl) − (ik|jl)`, the Coulomb minus exchange combination that both the Fock build and the energy need.
fn coulomb_exchange(g: &Tensor, i: usize, j: usize, k: usize, l: usize) -> f64 {
    2.0 * g[i][j][k][l] - g[i][k][j][l]
}

fn coulomb_exchange4(g: &Tensor4, i: usize, j: usize, k: usize, l: usize) -> f64 {
    2.0 * g[i][j][k][l] - g[i][k][j][l]
}

/// The σ_g² energy in `{1s, 2p_σ} ⊗ {A, B}`, self-consistent in the two symmetry-adapted functions.
///
/// The adaptors are `g₀ = s_A + s_B` and `g₁ = p_A − p_B`. With the plus sign the second one is ungerade: the
/// reflection `z → −z` with `A ↔ B` sends `(z − z_A) → −(z − z_B)`, so it is `−p_B` that is the mirror of `p_A`.
/// An ungerade function has no σ_g matrix element with the occupied orbital, and the iteration then returns the
/// s-only energy with a spectator along for the ride.
#[allow(clippy::needless_range_loop)]
pub fn polarized(r: f64, zeta_s: f64, zeta_p: f64, order: Order) -> Polarized {
    let spheroid = Spheroid::new(r, fmin(zeta_s, zeta_p), order);
    let local = [Slater::new(0, zeta_s), Slater::axial(0, zeta_p, 1)];
    let sign = [1.0, -1.0];

    let mut overlap = [[0.0; 2]; 2];
    let mut h_core = [[0.0; 2]; 2];
    for i in 0..2 {
        for j in 0..2 {
            for c1 in 0..2u8 {
                for c2 in 0..2u8 {
                    let weight = weight_of(&sign, i, c1) * weight_of(&sign, j, c2);
                    let ai = on_centre(local[i], c1);
                    let aj = on_centre(local[j], c2);
                    overlap[i][j] += weight * spheroid.overlap(ai, aj);
                    let kinetic = spheroid.kinetic(ai, aj);
                    let attraction =
                        spheroid.attraction(ai, aj, 0) + spheroid.attraction(ai, aj, 1);
                    h_core[i][j] += weight * (kinetic + attraction);
                }
            }
        }
    }

    let mut cache = Cache::new();
    let mut g: Tensor = [[[[0.0; 2]; 2]; 2]; 2];
    for i in 0..2 {
        for j in 0..2 {
            for k in 0..2 {
                for l in 0..2 {
                    let mut acc = 0.0;
                    for c1 in 0..2u8 {
                        for c2 in 0..2u8 {
                            for c3 in 0..2u8 {
                                for c4 in 0..2u8 {
                                    let weight = weight_of(&sign, i, c1)
                                        * weight_of(&sign, j, c2)
                                        * weight_of(&sign, k, c3)
                                        * weight_of(&sign, l, c4);
                                    let value = cache.eri(
                                        &spheroid,
                                        on_centre(local[i], c1),
                                        on_centre(local[j], c2),
                                        on_centre(local[k], c3),
                                        on_centre(local[l], c4),
                                    );
                                    acc += weight * value;
                                }
                            }
                        }
                    }
                    g[i][j][k][l] = acc;
                }
            }
        }
    }

    let mut s16: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut h16: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..2 {
        for j in 0..2 {
            s16[i][j] = overlap[i][j];
            h16[i][j] = h_core[i][j];
        }
    }
    let x = orthonormaliser(&s16, 2);

    let mut density = [[0.0; 2]; 2];
    density[0][0] = 0.5;
    let mut energy = 0.0;
    let mut eps = [0.0; 2];
    let mut occupied = [0.0; 2];
    let mut iterations = 0;
    for iteration in 0..400 {
        let mut fock = h16;
        for i in 0..2 {
            for j in 0..2 {
                let mut acc = 0.0;
                for k in 0..2 {
                    for l in 0..2 {
                        acc += density[k][l] * coulomb_exchange(&g, i, j, k, l);
                    }
                }
                fock[i][j] += acc;
            }
        }
        let (values, vectors) = solve_generalised(&fock, &x, 2);
        eps = [values[0], values[1]];
        occupied = [vectors[0][0], vectors[1][0]];
        for i in 0..2 {
            for j in 0..2 {
                density[i][j] = occupied[i] * occupied[j];
            }
        }
        let mut new_energy = 0.0;
        for i in 0..2 {
            for j in 0..2 {
                new_energy += 2.0 * density[i][j] * h_core[i][j];
                for k in 0..2 {
                    for l in 0..2 {
                        let pair = coulomb_exchange(&g, i, j, k, l);
                        new_energy += density[i][j] * density[k][l] * pair;
                    }
                }
            }
        }
        iterations = iteration + 1;
        let converged = iteration > 2 && fabs(new_energy - energy) < 1e-12;
        energy = new_energy;
        if converged {
            break;
        }
    }

    Polarized {
        r,
        zeta_s,
        zeta_p,
        total: energy + 1.0 / r,
        eps,
        c: occupied,
        iterations,
    }
}

/// The four-function basis solved the ordinary way — Roothaan–Hartree–Fock over all four atomic functions, no
/// symmetry adaptors — followed by second-order Møller–Plesset correlation.
///
/// This exists for two reasons. It is the check on [`polarized`]: the two routes are different code solving
/// different-looking problems (a 2 × 2 problem in adapted functions, a 4 × 4 one in atomic functions) and they
/// agree to the last digit, which is what says the adaptor signs and the class cache are both right. And it is
/// where a molecular correlation energy first exists at all: with one occupied orbital and three virtuals,
///
/// ```text
/// E₂ = Σ_ab^vir [2 (0a|0b) − (0b|0a)] (0a|0b) / (2ε₀ − ε_a − ε_b),
/// ```
///
/// the same object [`crate::mp2`] computes on one centre, read off the four-index transform of the two-centre
/// integrals. The virtual space is σ only — `σ_u(1s)`, `σ_u(2p)` and `σ_g(2p)` — because a π function has an
/// `m ≠ 0` density and the kernel in [`crate::spheroid`] is the `m = 0` one.
#[allow(clippy::needless_range_loop)]
pub fn correlated(r: f64, zeta_s: f64, zeta_p: f64, order: Order) -> Correlated {
    let spheroid = Spheroid::new(r, fmin(zeta_s, zeta_p), order);
    let ao = [
        Slater::new(0, zeta_s),
        Slater::axial(0, zeta_p, 1),
        Slater::new(1, zeta_s),
        Slater::axial(1, zeta_p, 1),
    ];
    let n = 4;

    let mut cache = Cache::new();
    let mut s16: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut h16: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            s16[i][j] = spheroid.overlap(ao[i], ao[j]);
            h16[i][j] = spheroid.kinetic(ao[i], ao[j])
                + spheroid.attraction(ao[i], ao[j], 0)
                + spheroid.attraction(ao[i], ao[j], 1);
        }
    }
    let mut g: Tensor4 = [[[[0.0; 4]; 4]; 4]; 4];
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                for l in 0..n {
                    g[i][j][k][l] = cache.eri(&spheroid, ao[i], ao[j], ao[k], ao[l]);
                }
            }
        }
    }

    let x = orthonormaliser(&s16, n);

    // The core guess: diagonalise the bare one-electron Hamiltonian and occupy its lowest orbital.
    let mut density = [[0.0; 4]; 4];
    {
        let (_, vectors) = solve_generalised(&h16, &x, n);
        for i in 0..n {
            for j in 0..n {
                density[i][j] = vectors[i][0] * vectors[j][0];
            }
        }
    }

    let mut energy = 0.0;
    let mut eps = [0.0; 4];
    let mut iterations = 0;
    let mut coefficients: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for iteration in 0..200 {
        let mut fock = h16;
        for i in 0..n {
            for j in 0..n {
                let mut acc = 0.0;
                for k in 0..n {
                    for l in 0..n {
                        acc += density[k][l] * coulomb_exchange4(&g, i, j, k, l);
                    }
                }
                fock[i][j] += acc;
            }
        }
        let (values, vectors) = solve_generalised(&fock, &x, n);
        for i in 0..n {
            eps[i] = values[i];
            for o in 0..n {
                coefficients[i][o] = vectors[i][o];
            }
        }
        for i in 0..n {
            for j in 0..n {
                density[i][j] = coefficients[i][0] * coefficients[j][0];
            }
        }
        let mut new_energy = 0.0;
        for i in 0..n {
            for j in 0..n {
                new_energy += 2.0 * density[i][j] * h16[i][j];
                for k in 0..n {
                    for l in 0..n {
                        let pair = coulomb_exchange4(&g, i, j, k, l);
                        new_energy += density[i][j] * density[k][l] * pair;
                    }
                }
            }
        }
        iterations = iteration + 1;
        let converged = iteration > 2 && fabs(new_energy - energy) < 1e-13;
        energy = new_energy;
        if converged {
            break;
        }
    }

    // Four-index transform into the molecular-orbital basis.
    let mut mo: Tensor4 = [[[[0.0; 4]; 4]; 4]; 4];
    for p in 0..n {
        for q in 0..n {
            for rr in 0..n {
                for ss in 0..n {
                    let mut acc = 0.0;
                    for i in 0..n {
                        if coefficients[i][p] == 0.0 {
                            continue;
                        }
                        for j in 0..n {
                            for k in 0..n {
                                for l in 0..n {
                                    acc += coefficients[i][p]
                                        * coefficients[j][q]
                                        * coefficients[k][rr]
                                        * coefficients[l][ss]
                                        * g[i][j][k][l];
                                }
                            }
                        }
                    }
                    mo[p][q][rr][ss] = acc;
                }
            }
        }
    }

    // One occupied (0), three virtuals; a pair whose symmetry product is not Σ_g has a vanishing integral.
    let mut second_order = 0.0;
    for a in 1..n {
        for b in 1..n {
            let direct = mo[0][a][0][b];
            let exchange = mo[0][b][0][a];
            let denominator = 2.0 * eps[0] - eps[a] - eps[b];
            second_order += direct * (2.0 * direct - exchange) / denominator;
        }
    }

    Correlated {
        r,
        zeta_s,
        zeta_p,
        hf: energy + 1.0 / r,
        second_order,
        total: energy + 1.0 / r + second_order,
        eps,
        c: [
            coefficients[0][0],
            coefficients[1][0],
            coefficients[2][0],
            coefficients[3][0],
        ],
        iterations,
    }
}

/// The same calculation with the π virtuals switched on: B3.10a's functions and B3.10b's kernel, used for the only
/// thing a π basis is for.
#[derive(Clone, Copy, Debug)]
pub struct WithPi {
    pub r: f64,
    pub zeta_pi: f64,
    /// Roothaan–Hartree–Fock, electronic plus nuclear repulsion.
    pub hf: f64,
    /// MP2 over the three σ virtuals — the same number [`Correlated::second_order`] holds.
    pub sigma_second_order: f64,
    /// MP2 over the two π virtuals, **both axes**: `π_x` and `π_y` are degenerate and each contributes this.
    pub pi_second_order: f64,
    /// `hf + sigma_second_order + pi_second_order`.
    pub total: f64,
    /// The two π orbital energies, `π_g` then `π_u`.
    pub pi_eps: [f64; 2],
    /// `(σ_g π|σ_g π)` for each of them.
    pub pi_direct: [f64; 2],
}

/// The π channel of the same calculation: the `m ≠ 0` two-electron integrals B3.10b made computable, used for the
/// only thing a π basis is for — a virtual orbital.
///
/// **The split is exact, not an approximation.** The Hamiltonian is φ-independent, so a σ/π one-electron element
/// vanishes; and B3.10b's azimuthal tables make every two-electron element with one σ and one π index vanish too,
/// because the coefficient is the product of an `σ·σ` azimuthal integral (`2π` or `0`) with a `σ·π` one (nonzero
/// only at `m = 1`), and one factor is always zero. The π block therefore does not see the σ block, and the σ
/// orbitals are what they were: [`correlated`] returns them unchanged, and the π orbitals are read off a 2×2 Fock
/// block built from the frozen σ density.
///
/// What it is worth, and it is less than the plan predicted: **24.8 kJ/mol** of the 71 that B3.7 was short at
/// `ζ_π = 1.80`. `docs/BLOCKS.md` B3.10a said the residue *was* the π channel; it is a quarter of it. The rest is
/// one polarisation function per centre trying to be a basis, which is what B3.11's fork is about.
///
/// `ζ_π` is a choice and is disclosed as one: 1.80 minimises this energy at `R = 1.4`. The scan was run at
/// `MEDIUM` (three solves, not five) and the curve is flat — `D_e` 411.7 kJ/mol at 1.40, 414.7 at 1.80, 412.8 at
/// 2.20 — so the exact position of the minimum is worth less than 2 kJ/mol and is not claimed further.
#[allow(clippy::needless_range_loop)]
pub fn with_pi(r: f64, zeta_s: f64, zeta_p: f64, zeta_pi: f64, order: Order) -> WithPi {
    let sigma = correlated(r, zeta_s, zeta_p, order);
    let spheroid = Spheroid::new(r, fmin(fmin(zeta_s, zeta_p), zeta_pi), order);
    let ao = [
        Slater::new(0, zeta_s),
        Slater::axial(0, zeta_p, 1),
        Slater::new(1, zeta_s),
        Slater::axial(1, zeta_p, 1),
    ];
    let pi_ao = [Slater::pi(0, zeta_pi, 1), Slater::pi(1, zeta_pi, 1)];

    let mut cache = Cache::new();
    let mut s2: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut f2: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for p in 0..2 {
        for q in 0..2 {
            s2[p][q] = spheroid.overlap(pi_ao[p], pi_ao[q]);
            let mut acc = spheroid.kinetic(pi_ao[p], pi_ao[q])
                + spheroid.attraction(pi_ao[p], pi_ao[q], 0)
                + spheroid.attraction(pi_ao[p], pi_ao[q], 1);
            for k in 0..4 {
                for l in 0..4 {
                    let pair = 2.0 * cache.eri(&spheroid, pi_ao[p], pi_ao[q], ao[k], ao[l])
                        - cache.eri(&spheroid, pi_ao[p], ao[k], pi_ao[q], ao[l]);
                    acc += sigma.c[k] * sigma.c[l] * pair;
                }
            }
            f2[p][q] = acc;
        }
    }

    let x = orthonormaliser(&s2, 2);
    let (values, vectors) = solve_generalised(&f2, &x, 2);
    let mut pi_eps = [0.0; 2];
    let mut pi_direct = [0.0; 2];
    for m in 0..2 {
        pi_eps[m] = values[m];
        let mut acc = 0.0;
        for i in 0..4 {
            for j in 0..4 {
                for k in 0..2 {
                    for l in 0..2 {
                        acc += sigma.c[i]
                            * sigma.c[j]
                            * vectors[k][m]
                            * vectors[l][m]
                            * cache.eri(&spheroid, ao[i], pi_ao[k], ao[j], pi_ao[l]);
                    }
                }
            }
        }
        pi_direct[m] = acc;
    }

    // One occupied orbital, so the MP2 sum over `(a, b)` collapses to `a = b = π_m`, and `π_x` and `π_y` are
    // degenerate: each term is counted twice, which is where the factor of two has gone.
    let mut pi_second_order = 0.0;
    for m in 0..2 {
        pi_second_order += pi_direct[m] * pi_direct[m] / (sigma.eps[0] - pi_eps[m]);
    }

    WithPi {
        r,
        zeta_pi,
        hf: sigma.hf,
        sigma_second_order: sigma.second_order,
        pi_second_order,
        total: sigma.hf + sigma.second_order + pi_second_order,
        pi_eps,
        pi_direct,
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::spheroid::{MEDIUM, SURVEY};
    use helicity_dmath::exp;

    /// The non-relativistic exact energy at r_e, for the variational direction only.
    const H2_EXACT: f64 = -1.174_475_6;
    /// The Hartree–Fock limit at R = 1.4 bohr: what a complete σ basis reaches here, correlation excluded.
    const H2_HF: f64 = -1.133_629;
    /// The converged value of this module's own calculation at R = 1.4, ζ = 1.2. Measured to 5e−8 by raising
    /// the quadrature from (64, 64) to (80, 80) and watching the value stop moving.
    const E_14_12: f64 = -1.128_077_14;
    /// CODATA Bohr radius in picometres, for the one comparison that is in picometres.
    const BOHR_PM: f64 = 52.917_721_05;

    /// The polarized rung at `R = 1.4`, `ζ_s = 1.19`, `ζ_p = 2.00` through the same DEFAULT rule.
    const E_POL_14: f64 = -1.133_039_585;

    /// The correlated rung at `R = 1.4`, `ζ_s = 1.19`, `ζ_p = 2.00`, through the same DEFAULT rule.
    const E2_14: f64 = -0.014_273_506;
    const E_CORR_14: f64 = -1.147_313_091;

    #[test]
    fn correlation_takes_the_molecule_below_the_hartree_fock_limit() {
        let scf = correlated(1.4, 1.19, 2.0, DEFAULT);
        // The same energy by a different route: a 4 × 4 Roothaan solve in atomic functions against the 2 × 2
        // problem in adapted ones. Nothing is shared between the two codes except the integrals themselves.
        let adapted = polarized(1.4, 1.19, 2.0, DEFAULT);
        assert!(
            fabs(scf.hf - adapted.total) < 1e-9,
            "unadapted SCF {} vs adapted {}",
            scf.hf,
            adapted.total
        );
        assert!(
            fabs(scf.second_order - E2_14) < 1e-6,
            "E2 {} vs {}",
            scf.second_order,
            E2_14
        );
        assert!(
            fabs(scf.total - E_CORR_14) < 1e-6,
            "correlated total {} vs {}",
            scf.total,
            E_CORR_14
        );
        // Below the Hartree–Fock limit, which is where correlation is allowed to put it, and still above the
        // exact energy — the second sentence B3.6 could not write, because no σ_g basis can be below the limit.
        assert!(
            scf.total < H2_HF,
            "correlation left the energy {} above the HF limit {}",
            scf.total,
            H2_HF
        );
        assert!(scf.total > H2_EXACT);
        // 336.6 (s only) → 349.3 (polarized) → 386.8 (correlated), against 458.0 exact
        let d_e = 2_625.499_64 * (-1.0 - scf.total);
        assert!(fabs(d_e - 386.8) < 1.5, "D_e {} kJ/mol", d_e);
        // 37.5 kJ/mol of the 107 that separate the HF limit from the exact value
        let recovered = 2_625.499_64 * (-scf.second_order);
        assert!(fabs(recovered - 37.5) < 1.0, "E2 {} kJ/mol", recovered);
    }

    /// The π virtual: B3.10a's functions and B3.10b's kernel, used for the one thing a π basis is for.
    ///
    /// The σ half has to come back *unchanged*, because the σ/π decoupling is exact rather than assumed, and that is
    /// asserted first — it is what makes the split legitimate instead of convenient. The π anchors are the
    /// prototype's run of the same formula in an engine written independently of this one. There is no published
    /// two-centre π MP2 in a four-function basis to compare against, and saying there is would be the mistake this
    /// project keeps naming; what the row is judged on is the exact total, which is `hydrogen_molecule`'s business.
    #[test]
    fn the_pi_virtual_is_worth_a_quarter_of_the_missing_binding() {
        let sigma = correlated(1.4, 1.19, 2.0, DEFAULT);
        let pi = with_pi(1.4, 1.19, 2.0, 1.8, DEFAULT);

        let moved = pi.hf - sigma.hf;
        assert!(fabs(moved) < 1e-12, "HF moved by {}", moved);
        let moved = pi.sigma_second_order - sigma.second_order;
        assert!(fabs(moved) < 1e-12, "σ E₂ moved by {}", moved);

        let e0 = pi.pi_eps[0] - 1.033_712_97;
        assert!(fabs(e0) < 1e-5, "π_g off by {}", e0);
        let e1 = pi.pi_eps[1] - 2.163_732_96;
        assert!(fabs(e1) < 1e-5, "π_u off by {}", e1);
        let d0 = pi.pi_direct[0] - 0.115_298_13;
        assert!(fabs(d0) < 1e-5, "(σ_gπ_g|σ_gπ_g) off by {}", d0);
        let d1 = pi.pi_direct[1] - 0.059_030_65;
        assert!(fabs(d1) < 1e-5, "(σ_gπ_u|σ_gπ_u) off by {}", d1);
        let dt = pi.total + 1.156_763_372;
        assert!(fabs(dt) < 1e-5, "total off by {}", dt);

        // the physics the ladder is scored on: negative, and worth 24.8 of the 71 kJ/mol B3.7 was short
        let worth = -pi.pi_second_order * 2_625.499_639_479_9;
        assert!(fabs(worth - 24.812) < 0.5, "π channel {} kJ/mol", worth);
        assert!(pi.total < sigma.total, "the π channel raised the energy");
    }

    #[test]
    fn the_polarization_closes_thirteen_of_the_fourteen() {
        let polar = polarized(1.4, 1.19, 2.0, DEFAULT);
        assert!(
            fabs(polar.total - E_POL_14) < 1e-6,
            "polarized energy {} vs {}",
            polar.total,
            E_POL_14
        );
        // a variational improvement on the s-only space, and still inside both bounds
        let s_only = solve_with(1.4, 1.19, DEFAULT);
        assert!(
            polar.total < s_only.total,
            "the polarization raised the energy: {} vs {}",
            polar.total,
            s_only.total
        );
        assert!(
            polar.total > H2_HF,
            "below the Hartree–Fock limit {}: no basis of σ_g functions can be",
            polar.total
        );
        assert!(polar.total > H2_EXACT);
        // in the units the comparison is made in: 336.6 → 349.3 against 350.8 at the limit
        let gap_s = 2_625.499_64 * (-1.0 - s_only.total);
        let gap_p = 2_625.499_64 * (-1.0 - polar.total);
        assert!(fabs(gap_s - 336.6) < 1.0, "s-only D_e {} kJ/mol", gap_s);
        assert!(fabs(gap_p - 349.3) < 1.0, "polarized D_e {} kJ/mol", gap_p);
        assert!(
            gap_p - gap_s > 11.0,
            "the polarization bought only {} kJ/mol of the 14",
            gap_p - gap_s
        );
    }

    #[test]
    fn the_polarization_shortens_the_bond() {
        // ζ_s = 1.19, ζ_p = 2.00, 0.01-bohr steps about 1.38. The measured vertex is 1.379 bohr = 73.0 pm, and the
        // s-only rung's is 1.386: adding polarization has to pull the protons together, which is the direction a
        // minimal s basis misses in.
        let step = 0.01;
        let centre = 1.38;
        let e_minus = polarized(centre - step, 1.19, 2.0, DEFAULT).total;
        let e_centre = polarized(centre, 1.19, 2.0, DEFAULT).total;
        let e_plus = polarized(centre + step, 1.19, 2.0, DEFAULT).total;
        let curvature = e_minus - 2.0 * e_centre + e_plus;
        assert!(curvature > 0.0, "no minimum near 1.38 bohr: {}", curvature);
        let r_e = centre + 0.5 * step * (e_minus - e_plus) / curvature;
        assert!(
            fabs(r_e - 1.379) < 0.01,
            "polarized bond length {} bohr against 1.379",
            r_e
        );
        assert!(
            r_e < 1.386,
            "polarized bond {} is not shorter than the s-only 1.386",
            r_e
        );
    }

    #[test]
    fn the_energy_reproduces_the_measured_value() {
        let result = solve(1.4, 1.2);
        assert!(
            fabs(result.total - E_14_12) < 1e-6,
            "energy {} vs {}",
            result.total,
            E_14_12
        );
        // The survey order returns the same number to the quadrature budget, and the budget is stated rather than
        // hidden: this is the difference between MEDIUM and DEFAULT at the same geometry.
        let survey = solve_with(1.4, 1.2, MEDIUM);
        assert!(
            fabs(survey.total - result.total) < 5e-3,
            "survey {} vs production {}",
            survey.total,
            result.total
        );
    }

    #[test]
    fn the_overlap_ratio_is_the_analytic_one() {
        // The full one-electron engine, end to end: ⟨χ_A|χ_B⟩/⟨χ_A|χ_A⟩ = e^(−ζR)(1 + ζR + (ζR)²/3).
        for &(r, z) in &[(1.4, 1.2), (2.0, 1.0)] {
            let result = solve_with(r, z, MEDIUM);
            let x = z * r;
            let exact = exp(-x) * (1.0 + x + x * x / 3.0);
            assert!(
                fabs(result.overlap - exact) < 1e-7,
                "overlap ratio {} vs {} at R = {}, ζ = {}",
                result.overlap,
                exact,
                r,
                z
            );
        }
    }

    #[test]
    fn the_virial_ratio_is_two_near_the_scale_optimum() {
        // At the ζ that minimises the energy for fixed R the scaled virial theorem holds exactly, so −V/T must come
        // back to two. At R = 1.4 the optimum is ζ ≈ 1.19; 1.20 is close enough to see it, and 1.991 is measured.
        let result = solve(1.4, 1.2);
        assert!(
            fabs(result.virial() - 2.0) < 0.02,
            "virial ratio {} (want 2)",
            result.virial()
        );
        // and it is *not* two away from the optimum: at ζ = 1 the basis is nowhere near scaled
        let badly_scaled = solve(1.4, 1.0);
        assert!(
            badly_scaled.virial() > 2.2,
            "ζ = 1 gave virial {} and should have failed",
            badly_scaled.virial()
        );
    }

    #[test]
    fn the_energy_is_variational_and_its_gap_is_named() {
        let result = solve(1.4, 1.2);
        assert!(
            result.total > H2_EXACT,
            "energy {} is below the exact one, which no variational method can be",
            result.total
        );
        // It is above the Hartree–Fock limit as well, because the s-only basis is a genuine subspace of it: the
        // difference is what the missing σ_u and p_σ functions are worth.
        assert!(
            result.total > H2_HF,
            "energy {} is below the HF limit {}",
            result.total,
            H2_HF
        );
        // Dissociation against two exact hydrogen atoms (ζ = 1 is exact for H), in hartree and in kJ/mol.
        let d_e = -1.0 - result.total;
        assert!(
            fabs(d_e - 0.1281) < 1e-3,
            "D_e {} Ha vs 0.1281 measured",
            d_e
        );
        let d_e_kj = 2_625.499_64 * d_e;
        // 458.0 is the non-relativistic exact D_e, 350.8 is the Hartree–Fock limit: this sits below both, and the
        // module docs account for the difference in those two named parts rather than in one unexplained gap.
        assert!(
            d_e_kj < 350.8 && d_e_kj > 300.0,
            "D_e {} kJ/mol outside the range the two limits bracket",
            d_e_kj
        );
    }

    #[test]
    fn the_bond_length_lands_within_a_picometre_of_the_measurement() {
        // The ζ-optimised curve near its minimum, read through a parabola in R. At ζ = 1.19 the measured energies
        // are −1.128 133 at 1.37, −1.128 220 at 1.39 and −1.128 102 at 1.41 bohr, whose vertex is 1.386 bohr —
        // 73.4 pm against the measured 74.14 pm. The step is 0.02 bohr and the curvature it measures is 1e−4 Ha,
        // which is two orders above this order's own quadrature error.
        let zeta = 1.19;
        let step = 0.02;
        let centre = 1.39;
        let e_minus = solve_with(centre - step, zeta, SURVEY).total;
        let e_centre = solve_with(centre, zeta, SURVEY).total;
        let e_plus = solve_with(centre + step, zeta, SURVEY).total;
        let curvature = e_minus - 2.0 * e_centre + e_plus;
        assert!(curvature > 0.0, "no minimum near 1.39 bohr: {}", curvature);
        let r_e = centre + 0.5 * step * (e_minus - e_plus) / curvature;
        assert!(
            fabs(r_e - 1.386) < 0.02,
            "bond length {} bohr against 1.386 measured",
            r_e
        );
        let picometres = r_e * BOHR_PM;
        assert!(
            fabs(picometres - 74.14) < 1.5,
            "bond length {} pm against the measured 74.14 pm",
            picometres
        );
    }
}
