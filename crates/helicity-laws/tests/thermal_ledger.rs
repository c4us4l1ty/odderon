//! The thermal wire, end to end: phase cells exchanging heat, a finite fuel source and radiation
//! to the environment, with every joule booked into `helicity-state`'s ledger — so the audit at
//! the end is a check on the whole arrangement, not on one function.
//!
//! The pattern this test demonstrates is the one `docs/HUA-INTEGRATION.md` hands to a voxel
//! simulation: exchanges book `±ΔQ` in the energy book (netting zero, which is the point —
//! conduction creates and destroys nothing), entropy produced by each downhill transfer is
//! booked against the second law, and the only entries in the open book are the named causes
//! where energy genuinely crosses the boundary: fuel in, radiation out. If any transfer lost or
//! invented a joule, `Ledger::audit` would show it as an unexplained residual.

use helicity_laws::thermo::{
    apply_radiation, exchange_between, FiniteSource, MaterialProps, PhaseCell,
};
use helicity_state::{Books, Ledger, Refusal};

fn water() -> MaterialProps {
    MaterialProps {
        density_kg_m3: 1000.0,
        conductivity_w_m_k: 0.6,
        emissivity: 0.95,
        cp_solid_j_kg_k: 2100.0,
        cp_liquid_j_kg_k: 4186.0,
        cp_gas_j_kg_k: 1996.0,
        melt_k: Some(273.15),
        latent_fusion_j_kg: 333_500.0,
        boil_k: Some(373.15),
        latent_vaporisation_j_kg: 2_257_000.0,
    }
}

fn copper() -> MaterialProps {
    MaterialProps {
        density_kg_m3: 8960.0,
        conductivity_w_m_k: 401.0,
        emissivity: 0.05,
        cp_solid_j_kg_k: 385.0,
        cp_liquid_j_kg_k: 385.0,
        cp_gas_j_kg_k: 385.0,
        melt_k: None,
        latent_fusion_j_kg: 0.0,
        boil_k: None,
        latent_vaporisation_j_kg: 0.0,
    }
}

#[test]
fn thermal_exchange_closes_the_ledger() {
    let mut hot = PhaseCell::new(copper(), 2.0, 1000.0).expect("copper");
    let mut ice = PhaseCell::new(water(), 1.0, 263.15).expect("ice");
    let mut fuel = FiniteSource::new(2_000_000.0, 4_000.0).expect("fuel");

    let mut ledger = Ledger::EMPTY;
    let h0 = hot.enthalpy_j() + ice.enthalpy_j();
    ledger
        .move_energy(h0, Books::ENERGY)
        .expect("initial state booking");

    let dt = 10.0;
    let mut fuel_in = 0.0;
    let mut radiated_out = 0.0;
    for _ in 0..4_000 {
        // Fuel burns against a demand; the energy enters only through the open book, named.
        let q_fuel = fuel.release_j(dt, 3_000.0);
        if q_fuel > 0.0 {
            hot.add_heat_j(q_fuel);
            ledger
                .book_open(q_fuel, "fuel chemical energy", Books::OPEN)
                .expect("fuel booking");
            fuel_in += q_fuel;
        }
        // Conduction: booked as equal and opposite legs of the energy book, plus the entropy
        // the downhill transfer produces, ΔS = ΔQ(1/T_cold − 1/T_hot) ≥ 0.
        let (ta, tb) = (hot.temperature_k(), ice.temperature_k());
        let dq = exchange_between(&mut hot, &mut ice, 5.0, dt);
        if dq != 0.0 {
            ledger.move_energy(-dq, Books::ENERGY).expect("hot leg");
            ledger.move_energy(dq, Books::ENERGY).expect("ice leg");
            let ds = dq * (1.0 / tb - 1.0 / ta);
            if ds > 0.0 {
                ledger.move_entropy(ds, Books::ENTROPY).expect("entropy");
            }
        }
        // Radiation to a cold sky: energy leaves through the open book, named.
        let q_rad = apply_radiation(&mut ice, 0.05, 250.0, dt);
        if q_rad != 0.0 {
            ledger
                .book_open(-q_rad, "radiation to environment", Books::OPEN)
                .expect("radiation booking");
            radiated_out += q_rad;
        }
    }

    // The ice melted (fuel in ≫ latent heat) and the books close on the measured state.
    assert!(ice.reading().melt_fraction >= 1.0, "ice should be melted");
    assert!(fuel.exhausted());
    let measured = hot.enthalpy_j() + ice.enthalpy_j();
    let audit = ledger.audit(measured);
    assert!(
        audit.passes(1e-9),
        "audit failed: booked={} measured={} relative={}",
        audit.booked,
        audit.measured,
        audit.relative
    );
    // The open book is exactly fuel-in minus radiation-out: no unnamed leakage.
    let expected_open = fuel_in - radiated_out;
    let open_err = (ledger.open() - expected_open).abs();
    assert!(
        open_err <= expected_open.abs() * 1e-9 + 1e-9,
        "open={} expected={expected_open}",
        ledger.open()
    );
    // The second law was booked, and it produced entropy.
    assert!(ledger.entropy() > 0.0);
    // The books refuse what they must: an undeclared book, an unnamed cause.
    assert_eq!(
        ledger.move_energy(1.0, Books::NONE),
        Err(Refusal::NotInMask(Books::ENERGY))
    );
    assert_eq!(
        ledger.book_open(1.0, "", Books::OPEN),
        Err(Refusal::UnnamedCause)
    );
    assert_eq!(
        ledger.move_entropy(-1.0, Books::ENTROPY),
        Err(Refusal::EntropyFell)
    );
}
