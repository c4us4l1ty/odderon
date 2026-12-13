//! Temporary: dump every B3 number the documentation quotes, so the prose can be checked against the code.

#[test]
fn dump() {
    use helicity_laws::{rhf, scf};

    let he_scf = scf::solve(2.0, -3.0, -0.55);
    let li_scf = scf::solve(3.0, -7.0, -1.5);
    let he = rhf::solve(2.0, 2, &rhf::HELIUM);
    let be = rhf::solve(4.0, 4, &rhf::BERYLLIUM);
    let li = rhf::solve(3.0, 2, &rhf::LITHIUM_PLUS);
    let hm = rhf::solve(1.0, 2, &rhf::HYDROGEN_MINUS);

    panic!(
        "SCF He E={:.9} eps={:.9} J={:.9} T? | SCF Li+ E={:.9} eps={:.9} J={:.9} \
         | RHF He E={:.9} T={:.9} vir={:.2e} homo={:.9} IE={:.4} \
         | RHF Be E={:.9} T={:.9} vir={:.2e} homo={:.9} e0={:.9} IE={:.4} \
         | RHF Li+ E={:.9} homo={:.9} IE={:.4} | RHF H- E={:.9} homo={:.9} IE={:.4}",
        he_scf.energy,
        he_scf.epsilon,
        he_scf.repulsion,
        li_scf.energy,
        li_scf.epsilon,
        li_scf.repulsion,
        he.energy,
        he.kinetic,
        he.virial_residual(),
        he.homo(),
        he.ionisation_ev(),
        be.energy,
        be.kinetic,
        be.virial_residual(),
        be.homo(),
        be.orbitals[0],
        be.ionisation_ev(),
        li.energy,
        li.homo(),
        li.ionisation_ev(),
        hm.energy,
        hm.homo(),
        hm.ionisation_ev(),
    );
}
