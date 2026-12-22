//! What the filling itself is held to: the sequence, the electron count, and the moves the search can make.

use super::aufbau;
use crate::generated_table::AUFBAU;

#[test]
fn aufbau_fills_the_madelung_sequence_in_order() {
    // Twenty-nine electrons by the sequence alone: 4s fills before 3d, so the raw count is 3d9 4s2 -- which
    // is exactly the configuration the energy search has to improve into copper's 3d10 4s1.
    let shells = aufbau(29.0).unwrap();
    assert_eq!(shells.len(), 7);
    assert_eq!((shells[5].n, shells[5].l, shells[5].electrons), (4, 0, 2.0));
    assert_eq!((shells[6].n, shells[6].l, shells[6].electrons), (3, 2, 9.0));
}

#[test]
fn aufbau_counts_every_electron_it_is_given() {
    for electrons in [1.0, 10.0, 29.0, 57.0, 92.0, 118.0] {
        let shells = aufbau(electrons).unwrap();
        let total: f64 = shells.iter().map(|shell| shell.electrons).sum();
        assert_eq!(total, electrons, "{electrons} electrons");
        for shell in &shells {
            let capacity = 2.0 * (2.0 * shell.l as f64 + 1.0);
            assert!(shell.electrons > 0.0 && shell.electrons <= capacity);
        }
    }
}

#[test]
fn aufbau_holds_exactly_the_periodic_table() {
    assert!(aufbau(118.0).is_ok());
    assert!(aufbau(119.0).is_err());
    assert_eq!(AUFBAU.len(), 19);
}
