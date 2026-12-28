use super::periodic_fock_tests::split;
use super::*;

const SIDE: f64 = 4.0;
const SITE: [Site; 1] = [Site {
    at: [0.0; 3],
    charge: 2.0,
    ecp: None,
}];

fn shell(p: Primitive) -> Function {
    Function::new(&[p], &[1.0])
}

#[test]
fn s_attraction_preserves_the_old_arithmetic() {
    let a = Primitive::s([0.17, -0.24, 0.31], 1.3);
    let b = Primitive::s([-0.51, 0.24, 0.61], 0.8);
    let gamma = a.alpha + b.alpha;
    let centre = core::array::from_fn(|i| (a.alpha * a.centre[i] + b.alpha * b.centre[i]) / gamma);
    let separation = (0..3).fold(0.0, |sum, i| {
        let delta = a.centre[i] - b.centre[i];
        sum + delta * delta
    });
    let charge = a.norm()
        * b.norm()
        * exp(-a.alpha * b.alpha / gamma * separation)
        * pow_of(PI / gamma, 1.5);
    for alpha in [0.7, 1.0, 1.3] {
        let cut = split(SIDE, alpha, gamma);
        let old = charge * s_attraction_piece(centre, gamma, &SITE, &Lattice::cubic(SIDE), cut);
        let new = attraction_piece(&a, &b, &SITE, &Lattice::cubic(SIDE), cut);
        assert_ne!(old, 0.0);
        assert_eq!(new.to_bits(), old.to_bits());
    }
}

#[test]
fn cubic_attraction_has_the_expected_parity_and_axis_symmetry() {
    let s = Primitive::s([0.0; 3], 1.2);
    let p = [0, 1, 2].map(|axis| Primitive::component([0.0; 3], 1.2, 1, axis));
    let cut = split(SIDE, 1.0, 2.4);
    let v = |a, b| attraction_piece(a, b, &SITE, &Lattice::cubic(SIDE), cut);
    let diagonal = v(&p[0], &p[0]);
    assert!(fabs(diagonal) > 0.1);
    for (i, a) in p.iter().enumerate() {
        assert!(fabs(v(a, a) - diagonal) < 1e-12);
        assert!(fabs(v(a, &s)) < 1e-12);
        for b in &p[..i] {
            assert!(fabs(v(a, b)) < 1e-12);
        }
    }
}

/// A zero monopole does not imply a zero finite-G transform. A displaced site makes the odd
/// integral nonzero. Differentiate the old s path with respect to one primitive centre;
/// for exponent zeta its derivative is sqrt(zeta) times the normalised p primitive.
#[test]
fn angular_attraction_matches_the_s_centre_derivative() {
    let centre = [0.45, 0.0, 0.0];
    let a = Primitive::s(centre, 1.6);
    let p = Primitive::component(centre, 1.6, 1, 0);
    let cut = split(SIDE, 1.0, 3.2);
    let displaced = |dx| {
        let b = Primitive::s([centre[0] + dx, 0.0, 0.0], 1.6);
        attraction_piece(&a, &b, &SITE, &Lattice::cubic(SIDE), cut)
    };
    let h = 1e-4;
    let quotient = (displaced(h) - displaced(-h)) / (2.0 * h * sqrt(1.6));
    let exact = attraction_piece(&a, &p, &SITE, &Lattice::cubic(SIDE), cut);
    assert_eq!(overlap(&a, &p), 0.0);
    assert!(fabs(exact) > 0.1);
    assert!(
        fabs(exact - quotient) < 1e-7,
        "{exact:.12} vs {quotient:.12}"
    );
    assert!(fabs(exact - attraction_piece(&p, &a, &SITE, &Lattice::cubic(SIDE), cut)) < 1e-12);
}

#[test]
fn angular_fock_is_split_independent() {
    let centre = [0.45, 0.0, 0.0];
    let s = Primitive::s(centre, 1.6);
    let p = Primitive::component(centre, 1.6, 1, 0);
    let d = Primitive::component(centre, 1.6, 2, 0);
    let basis = [shell(s), shell(p)];
    let mut density = periodic_fock_tests::occupation(1.5);
    density[1][1] = 0.5;
    density[0][1] = 0.25;
    density[1][0] = 0.25;
    let alphas = [0.7, 1.0, 1.3];
    let mut energies = [0.0; 3];
    let mut bare = [0.0; 3];
    let mut corrected_d = [0.0; 3];
    for (i, alpha) in alphas.into_iter().enumerate() {
        let cut = split(SIDE, alpha, 3.2);
        let f = periodic_fock(&basis, &density, &SITE, &Lattice::cubic(SIDE), cut).unwrap();
        let kappa = PI / (SIDE * SIDE * SIDE * alpha * alpha);
        energies[i] = f.total;
        bare[i] = attraction_piece(&p, &p, &SITE, &Lattice::cubic(SIDE), cut);
        corrected_d[i] = attraction_piece(&s, &d, &SITE, &Lattice::cubic(SIDE), cut)
            + kappa * SITE[0].charge * overlap(&s, &d);
    }
    let span = |values: [f64; 3]| {
        values
            .into_iter()
            .fold(f64::NEG_INFINITY, helicity_dmath::fmax)
            - values.into_iter().fold(f64::INFINITY, helicity_dmath::fmin)
    };
    assert!(
        span(energies) < 1e-9,
        "energy span {:.3e}: {energies:?}",
        span(energies)
    );
    assert!(span(corrected_d) < 1e-9, "s-d attraction: {corrected_d:?}");
    let [lo, _, hi] = alphas;
    let predicted = PI * SITE[0].charge * overlap(&p, &p) / (SIDE * SIDE * SIDE)
        * (1.0 / (lo * lo) - 1.0 / (hi * hi));
    assert!(predicted > 0.1);
    assert!(
        fabs(span(bare) - predicted) < 1e-9,
        "uncorrected p-p: {bare:?}"
    );
}

#[test]
fn sp_scf_is_stationary_and_lowers_the_energy() {
    // Displace the basis, not the site: inversion about the site otherwise forbids s-p
    // mixing, and a strictly lower energy would not be a valid requirement.
    let centre = [0.45, 0.0, 0.0];
    let basis = [
        shell(Primitive::s(centre, 1.6)),
        shell(Primitive::component(centre, 1.6, 1, 0)),
    ];
    let cut = split(SIDE, 1.0, 3.2);
    let small = periodic_scf(&basis[..1], &SITE, &Lattice::cubic(SIDE), cut, 2, 60).unwrap();
    let large = periodic_scf(&basis, &SITE, &Lattice::cubic(SIDE), cut, 2, 60).unwrap();
    assert!(
        small.converged && large.converged,
        "residual {:.3e}",
        large.stationarity
    );
    assert!(stationarity(&large.matrix, &large.density, &large.overlap, 2) < 1e-9);
    assert!(
        large.energy < small.energy,
        "{} vs {}",
        large.energy,
        small.energy
    );
}

#[test]
fn angular_assembly_preserves_input_refusals() {
    let basis = [shell(Primitive::component([0.0; 3], 1.6, 1, 0)); MAX_FUNCTIONS + 1];
    let density = periodic_fock_tests::occupation(2.0);
    let cut = split(SIDE, 1.0, 3.2);
    assert!(matches!(
        periodic_fock(&[], &density, &SITE, &Lattice::cubic(SIDE), cut),
        Err(EwaldError::Empty)
    ));
    assert!(matches!(
        periodic_fock(&basis, &density, &SITE, &Lattice::cubic(SIDE), cut),
        Err(EwaldError::Basis { .. })
    ));
    assert!(matches!(
        periodic_fock(&basis[..1], &density, &SITE, &Lattice::cubic(0.0), cut),
        Err(EwaldError::Lattice { .. })
    ));
    assert!(matches!(
        periodic_fock(
            &basis[..1],
            &density,
            &SITE,
            &Lattice::cubic(SIDE),
            Split { images: 0, ..cut }
        ),
        Err(EwaldError::NoImages)
    ));
    assert!(matches!(
        periodic_scf(&basis[..1], &SITE, &Lattice::cubic(SIDE), cut, 1, 60),
        Err(EwaldError::Occupation { .. })
    ));
}
