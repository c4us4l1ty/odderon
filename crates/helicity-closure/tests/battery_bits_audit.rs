//! Raw snapshot for auditing the battery report without losing bits to its formatter.
//! Compare snapshots across builds with `diff`; this is not a new physical oracle.

use helicity_closure::{battery, block_rows};

#[test]
#[ignore = "audit export: run with --ignored --nocapture and compare the raw rows across builds"]
fn battery_bits_snapshot() {
    let rows = battery::ROWS
        .iter()
        .map(|r| (r.id, r.measure, r.published))
        .chain(block_rows().map(|r| (r.id, r.measure, r.published)));
    println!("cargo run -q -p helicity-closure --example battery-report");
    println!(
        "cargo test -q -p helicity-closure --test battery_bits_audit -- --ignored --nocapture"
    );
    println!("| row | computed f64 bits | external reference f64 bits | computed decimal | reference decimal |");
    println!("| --- | --- | --- | --- | --- |");
    let mut seen = std::collections::BTreeSet::new();
    for (id, measure, published) in rows {
        let computed = measure();
        assert!(seen.insert(id), "duplicate battery row: {id}");
        assert!(
            computed.is_finite() && published.is_finite(),
            "nonfinite battery row: {id}"
        );
        println!(
            "| {id} | {:016x} | {:016x} | {computed:.17e} | {published:.17e} |",
            computed.to_bits(),
            published.to_bits()
        );
    }
    assert_eq!(seen.len(), helicity_closure::summarise().total);
}
