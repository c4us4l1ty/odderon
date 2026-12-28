//! **The ECP in the lattice sums (M3 rung 2):** gold's sixty-electron core rides the same image sums as the
//! nuclei it replaces. Two gates, at the primitive fcc cell (`a = 4.078 Å`, one Au at the origin, charge 19,
//! [`AU_DEF2`](crate::ecp::AU_DEF2) seated):
//!
//! * [`the_lattice_ecp_sum_matches_pyscf_pbc`] — the ECP Bloch double sum `Σ_{T,S} ⟨φ^T|V^S|φ^0⟩`, written out
//!   primitive by primitive through [`crate::ecp::matrix_element`] ([`lattice_ecp_bloch_sum`]), against PySCF's
//!   pbc ECP-only matrix (`tests/fixtures/au-pbc-ecp-def2svp.txt` = `hcore − kin − nuc` with the Ewald nuclear
//!   matrix; PySCF's pbc ECP is that same double sum, evaluated by its incore engine), translated by the `g(w)`
//!   convention factors and the `d`/`f` component order of [`crate::ecp`]'s module docs. The comparison runs on
//!   the hard cases — the tightest `s`, the two `α ≈ 0.05` diffuse shells whose Bloch cross terms reach five
//!   cells, both `d` shells, an `f` — with the image box sized per primitive pair by its smallest exponent (the
//!   tail is the diffuse functions', not the ECP's: the ECP Gaussians are short-ranged, the basis functions are
//!   not, and at `α = 0.054` the sum is still converging at three shells, 0.016 short — measured).
//! * [`the_screened_home_carries_the_same_ecp_sum`] — the screened assembly carries exactly that double sum,
//!   checked internally against [`lattice_ecp_bloch_sum`] over the assembly's own per-pair image radii, the
//!   same sum written out
//!   primitive by primitive through [`crate::ecp::matrix_element`] with no screened machinery in between. The
//!   subset spans `s`, `p`, `d` and `f` shapes, so the test stays quick while exercising every path the ECP
//!   term takes through the assembly (the `s`–`s` shortcut included — it is stood down when a site carries an
//!   ECP, since [`s_attraction_piece`] knows nothing of ECPs).

use super::*;

/// Half the conventional cube edge, in bohr: `2.039 Å × 1.8897261246257702`, the factor PySCF's Angstrom
/// conversion uses — the gate's lattice is then the reference's lattice bit for bit.
const HALF_EDGE: f64 = 3.853_151_568_111_945_5;

fn au_lattice() -> Lattice {
    Lattice::new([
        [0.0, HALF_EDGE, HALF_EDGE],
        [HALF_EDGE, 0.0, HALF_EDGE],
        [HALF_EDGE, HALF_EDGE, 0.0],
    ])
    .expect("a primitive fcc cell")
}

/// def2-SVP gold's 37 Cartesian functions at the origin, from the committed fixture.
fn au_functions() -> Vec<Function> {
    let text = include_str!("../../../tests/fixtures/au-def2-svp.json");
    let au = crate::basis::basis_cartesian(text, 79).expect("gold is in the fixture");
    assert_eq!(au.functions(), 37, "def2-SVP gold, Cartesian");
    let placeholder = Function::new(&[Primitive::s([0.0; 3], 1.0)], &[1.0]);
    let mut functions = alloc::vec![placeholder; 37];
    let written = crate::contraction::placement([0.0; 3], &au, &mut functions).expect("room");
    assert_eq!(written, 37);
    functions
}

fn au_site(ecp: Option<crate::ecp::Ecp>) -> [Site; 1] {
    [Site {
        at: [0.0; 3],
        charge: 19.0,
        ecp,
    }]
}

/// The ECP part of `home_one_electron`'s matrix — the assembly with the ECP seated minus the identical
/// assembly without it (same charge, same split, so the nuclear, reciprocal and κ pieces cancel exactly and
/// only the ECP term remains).
fn screened_ecp_part(
    basis: &[Function],
    sites_ecp: &[Site],
    sites_plain: &[Site],
    lattice: &Lattice,
    split: Split,
) -> Vec<Vec<f64>> {
    let (one_ecp, _, _) = home_one_electron(basis, sites_ecp, lattice, split);
    let (one_plain, _, _) = home_one_electron(basis, sites_plain, lattice, split);
    let n = basis.len();
    let mut part = alloc::vec![alloc::vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..n {
            part[i][j] = one_ecp[i][j] - one_plain[i][j];
        }
    }
    part
}

/// The Bloch double sum `Σ_{T,S} ⟨φ^T|V^S|φ^0⟩` over a truncated image set, written out primitive by primitive
/// through [`crate::ecp::matrix_element`] — no screened machinery (no quadrature, no Ewald split) anywhere.
/// `T` ranges over images of the first function out to `t_radius(αa, αb)` cells (the tail is the diffuse
/// function's), and `S` over the `base ± s_halfwidth(γ)` window [`cell_of`] centres on the pair density (γ
/// the pair's exponent sum — the ECP Gaussian's reach from the pair), plus, when `site_of_translated` is set,
/// the ECP site under the translated function and the home site. Two instantiations are gated: the assembly's
/// own set (the library's [`image_radius`]/[`ecp_halfwidth`] rules at floor 1, no extras —
/// [`the_screened_home_carries_the_same_ecp_sum`], where the comparison isolates bookkeeping from truncation),
/// and the converged set sized per pair by exponent ([`the_lattice_ecp_sum_matches_pyscf_pbc`]).
fn lattice_ecp_bloch_sum(
    basis: &[Function],
    lattice: &Lattice,
    t_radius: &dyn Fn(f64, f64) -> i32,
    s_halfwidth: &dyn Fn(f64) -> i32,
    site_of_translated: bool,
) -> Vec<Vec<f64>> {
    let ecp = crate::ecp::AU_DEF2;
    let n = basis.len();
    let mut sum = alloc::vec![alloc::vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let mut value = 0.0;
            for a in 0..basis[i].count() {
                let pa0 = basis[i].primitive(a);
                for b in 0..basis[j].count() {
                    let pb = basis[j].primitive(b);
                    let gamma = pa0.alpha + pb.alpha;
                    let tr = t_radius(pa0.alpha, pb.alpha);
                    let hw = s_halfwidth(gamma);
                    for tx in -tr..=tr {
                        for ty in -tr..=tr {
                            for tz in -tr..=tr {
                                let pa = translated(pa0, [tx, ty, tz], lattice);
                                let base = cell_of(lattice, pair_density(&pa, pb).0);
                                let mut sites: Vec<[i32; 3]> = alloc::vec::Vec::new();
                                for sx in base[0] - hw..=base[0] + hw {
                                    for sy in base[1] - hw..=base[1] + hw {
                                        for sz in base[2] - hw..=base[2] + hw {
                                            sites.push([sx, sy, sz]);
                                        }
                                    }
                                }
                                if site_of_translated {
                                    for extra in [[tx, ty, tz], [0, 0, 0]] {
                                        if !sites.contains(&extra) {
                                            sites.push(extra);
                                        }
                                    }
                                }
                                for site in sites {
                                    let centre = lattice.to_cartesian([
                                        site[0] as f64,
                                        site[1] as f64,
                                        site[2] as f64,
                                    ]);
                                    value += basis[i].coefficient(a)
                                        * basis[j].coefficient(b)
                                        * crate::ecp::matrix_element(&pa, pb, &ecp, centre);
                                }
                            }
                        }
                    }
                }
            }
            sum[i][j] = value;
            sum[j][i] = value;
        }
    }
    sum
}

/// PySCF index → ours and the `g` factors, for the 37 Au functions — the Au block of the molecular gate in
/// `crate::ecp`, minus hydrogen.
fn pyscf_translation() -> ([usize; 37], [f64; 37]) {
    let mut map = [0usize; 37];
    for (i, slot) in map.iter_mut().enumerate() {
        *slot = i;
    }
    let mut g = [1.0f64; 37];
    let d = [0usize, 3, 4, 1, 5, 2];
    for base in [15usize, 21] {
        for (p, o) in d.iter().enumerate() {
            map[base + p] = base + o;
        }
    }
    let gd = [
        crate::ecp::factor(2, 0, 0),
        crate::ecp::factor(1, 1, 0),
        crate::ecp::factor(1, 1, 0),
        crate::ecp::factor(2, 0, 0),
        crate::ecp::factor(1, 1, 0),
        crate::ecp::factor(2, 0, 0),
    ];
    for base in [15usize, 21] {
        for (slot, value) in g[base..base + 6].iter_mut().zip(&gd) {
            *slot = *value;
        }
    }
    let f = [0usize, 3, 4, 5, 9, 7, 1, 6, 8, 2];
    for (p, o) in f.iter().enumerate() {
        map[27 + p] = 27 + o;
    }
    let gf = [
        crate::ecp::factor(3, 0, 0),
        crate::ecp::factor(2, 1, 0),
        crate::ecp::factor(2, 1, 0),
        crate::ecp::factor(2, 1, 0),
        crate::ecp::factor(1, 1, 1),
        crate::ecp::factor(2, 1, 0),
        crate::ecp::factor(3, 0, 0),
        crate::ecp::factor(2, 1, 0),
        crate::ecp::factor(2, 1, 0),
        crate::ecp::factor(3, 0, 0),
    ];
    for (slot, value) in g[27..37].iter_mut().zip(&gf) {
        *slot = *value;
    }
    (map, g)
}

#[test]
fn the_lattice_ecp_sum_matches_pyscf_pbc() {
    let basis = au_functions();
    let lattice = au_lattice();
    // The hard cases, ours-indexed: the tightest s (0), the two alpha ~ 0.05 diffuse shells (5: s, 12: p) whose
    // Bloch tails are the long poles of the lattice sum, both d shells' xx (15, 21) and an f (27). Image boxes
    // are sized per primitive pair by exponent (see lattice_ecp_bloch_sum's docs): five cells for the
    // alpha ~ 0.05 pairs, whose sum is still converging at three (0.016 short there, measured through the
    // screened assembly during development), three for the alpha = 0.165 d shell, two for the rest.
    let subset_idx = [0usize, 5, 12, 15, 21, 27];
    let subset: Vec<Function> = subset_idx.iter().map(|&i| basis[i]).collect();
    let ours = lattice_ecp_bloch_sum(
        &subset,
        &lattice,
        &|aa: f64, ab: f64| {
            let alpha_min = if aa < ab { aa } else { ab };
            if alpha_min <= 0.1 {
                5
            } else if alpha_min <= 0.3 {
                3
            } else {
                2
            }
        },
        &|gamma: f64| if gamma <= 0.25 { 2 } else { 1 },
        true,
    );
    let (map, g) = pyscf_translation();
    let mut inv = [0usize; 37];
    for (pyscf, ours_idx) in map.iter().enumerate() {
        inv[*ours_idx] = pyscf;
    }
    let text = include_str!("../../../tests/fixtures/au-pbc-ecp-def2svp.txt");
    let mut reference = [[0.0f64; 37]; 37];
    let mut row = 0usize;
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        for (col, tok) in line.split_whitespace().enumerate() {
            reference[row][col] = tok.parse::<f64>().expect("fixture number");
        }
        row += 1;
    }
    assert_eq!(row, 37);
    let mut worst = 0.0f64;
    let mut at = (0usize, 0usize);
    for (pi, &oi) in subset_idx.iter().enumerate() {
        for (pj, &oj) in subset_idx.iter().enumerate() {
            let (fi, fj) = (inv[oi], inv[oj]);
            let translated = g[fi] * g[fj] * ours[pi][pj];
            let diff = (translated - reference[fi][fj]).abs();
            if diff > worst {
                worst = diff;
                at = (oi, oj);
            }
        }
    }
    // The tolerance is PySCF's floor, not ours: this sum is converged (invariant to the image box growing
    // 5 -> 7 shells at 2e-12, and to SERIES_SKIP tightening 1e-12 -> 1e-18 at 4e-10, both measured), while
    // PySCF's incore engine screens image pairs and drops ~2e-4 at the worst element (the alpha ~ 0.05
    // cross term (12, 5)). 1e-3 is that floor with margin; the operator itself is gated at 1e-8
    // molecularly (crate::ecp) and the assembly's bookkeeping at 1e-8 in the next test.
    assert!(worst < 1e-3, "worst |ΔECP| {worst} at ours indices {at:?}");
}

#[test]
fn the_screened_home_carries_the_same_ecp_sum() {
    let basis = au_functions();
    let lattice = au_lattice();
    // A spread that touches every shell shape: the first s, a p, both d shapes, the f shapes. The screened
    // machinery is per-primitive-pair, so a subset exercises it exactly as the whole basis would — at a
    // fortieth of the cost.
    let subset: Vec<Function> = [0usize, 6, 15, 18, 21, 27, 31, 36]
        .iter()
        .map(|&i| basis[i])
        .collect();
    let split = Split {
        alpha: 0.5,
        images: 1,
        harmonics: 4,
        order: QUADRATURE_ORDER,
    };
    let screened = screened_ecp_part(
        &subset,
        &au_site(Some(crate::ecp::AU_DEF2)),
        &au_site(None),
        &lattice,
        split,
    );
    // The assembly's own radii at the same floor the split above passes: the per-pair function box and the
    // ECP site window, both from the library's rules — the comparison then isolates bookkeeping (cell
    // centring, windows, signs) from truncation, with the radii themselves gated against PySCF above and
    // by the Au+H Fock gate in `au_h_scf_tests`.
    let shortest = shortest_vector(&lattice);
    let beta_min = ecp_beta_min(&crate::ecp::AU_DEF2);
    let direct = lattice_ecp_bloch_sum(
        &subset,
        &lattice,
        &|aa: f64, ab: f64| image_radius(aa * ab / (aa + ab), shortest, split.images),
        &|gamma: f64| ecp_halfwidth(gamma, beta_min, shortest, split.images),
        false,
    );
    let n = subset.len();
    let mut worst = 0.0f64;
    let mut at = (0usize, 0usize);
    for i in 0..n {
        for j in 0..n {
            let diff = (screened[i][j] - direct[i][j]).abs();
            if diff > worst {
                worst = diff;
                at = (i, j);
            }
        }
    }
    assert!(
        worst < 1e-8,
        "screened vs direct ECP sum disagrees by {worst} at subset indices {at:?}"
    );
}
