//! Print the battery table, and fail the build if any row does.
//!
//! Run by CI (`ci.yml`, "battery report") so the numbers are in the log of every push, and by hand while
//! working on a block:
//!
//! ```text
//! cargo run -q -p helicity-closure --example battery-report
//! ```
//!
//! Exit code 1 if any row fails, which is what makes it a gate rather than a newsletter.

use std::string::String;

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

    let summary = helicity_closure::summarise();
    if summary.failed > 0 {
        eprintln!(
            "\nbattery FAILED: {} of {} rows outside their gate.",
            summary.failed, summary.total
        );
        std::process::exit(1);
    }
    let (passed, total) = (summary.passed, summary.total);
    println!("\npassed {passed}/{total} rows");
}
