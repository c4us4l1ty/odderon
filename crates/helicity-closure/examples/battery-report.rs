//! Print the tables, and fail the build if any row fails.
//!
//! Run by CI (`ci.yml`, "battery report") so the numbers are in the log of every push, and by hand while
//! working on a block:
//!
//! ```text
//! cargo run -q -p helicity-closure --example battery-report
//! ```
//!
//! Exit code 1 if any row fails — in the B0 battery or in either block table — which is what makes it a gate
//! rather than a newsletter.

use std::string::String;

use helicity_closure::rules::passes;

fn main() {
    let mut out = String::new();
    helicity_closure::write_report(&mut out).expect("the report writes to a String");

    // Header prose, so a reader who finds this in a CI log knows what they are looking at.
    println!("Helicity - physics closure, B0 metrology");
    println!(
        "Each row: a published measurement, the dataset and revision it came from, a\n\
         derivation that recomputes it, and the band it must agree within. d/sigma is the\n\
         disagreement in units of the published uncertainty; gate is the band actually\n\
         required (5x our propagated input sigma, for rows that consume measured constants).\n"
    );
    print!("{}", out);

    let mut blocks = String::new();
    helicity_closure::gravity::write_report(&mut blocks).expect("the report writes to a String");
    blocks.push('\n');
    helicity_closure::spectra::write_report(&mut blocks).expect("the report writes to a String");
    blocks.push('\n');
    helicity_closure::entanglement::write_report(&mut blocks)
        .expect("the report writes to a String");
    blocks.push('\n');
    helicity_closure::matter::write_report(&mut blocks).expect("the report writes to a String");
    println!("{blocks}");

    let summary = helicity_closure::summarise();
    let mut block_failed = 0;
    let mut block_total = 0;
    let rows = helicity_closure::gravity::ROWS
        .iter()
        .chain(helicity_closure::spectra::ROWS.iter())
        .chain(helicity_closure::entanglement::ROWS.iter())
        .chain(helicity_closure::matter::ROWS.iter());
    for row in rows {
        block_total += 1;
        if !passes(row) {
            block_failed += 1;
        }
    }

    let (passed, total) = (summary.passed, summary.total);
    println!(
        "passed {passed}/{total} metrology rows, {} block rows",
        block_total
    );
    if summary.failed > 0 || block_failed > 0 {
        eprintln!(
            "\nFAILED: {} of {} metrology rows and {} of {} block rows outside their gate.",
            summary.failed, summary.total, block_failed, block_total
        );
        std::process::exit(1);
    }
}
