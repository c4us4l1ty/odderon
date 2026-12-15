//! Print the tables, and fail the build if any row fails.
//!
//! Run by CI (`ci.yml`, "battery report") so the numbers are in the log of every push, and by hand while
//! working on a block:
//!
//! ```text
//! cargo run -q -p helicity-closure --example battery-report
//! ```
//!
//! Exit code 1 if any row fails — in the B0 battery or in any block table — which is what makes it a gate
//! rather than a newsletter.
//!
//! The footer is one count over *every* row, from `helicity_closure::all_rows`. It used to be two counts — a
//! summary over the metrology rows and a hand-rolled loop over the block rows — which meant the number the
//! project exists to publish had no single definition anywhere in the code.

use std::string::String;

fn main() {
    let mut out = String::new();
    helicity_closure::write_report(&mut out).expect("the report writes to a String");

    // Header prose, so a reader who finds this in a CI log knows what they are looking at.
    println!("Helicity - physics closure, every block");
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
    blocks.push('\n');
    helicity_closure::hydrogen_molecule::write_report(&mut blocks)
        .expect("the report writes to a String");
    println!("{blocks}");

    let summary = helicity_closure::summarise();
    println!(
        "passed {}/{} rows, {} of them speculative (T3)",
        summary.passed, summary.total, summary.speculative
    );
    if summary.failed > 0 {
        eprintln!(
            "\nFAILED: {} of {} rows outside their gate.",
            summary.failed, summary.total
        );
        std::process::exit(1);
    }
}
