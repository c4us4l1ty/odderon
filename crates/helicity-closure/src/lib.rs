//! # `helicity-closure` — the battery, and the harness that scores it
//!
//! The claim this crate exists to make checkable: **every number the world computes is compared against a
//! published measurement, at a pinned revision, with a gate that can fail.**
//!
//! A battery row is a published value, the comparison class, the tier, the dataset and revision, and a function
//! that computes the same quantity from the model. The harness runs them and prints one table. Blocks B0–B9
//! (`docs/BLOCKS.md`) each add rows; none of them can add a row without a measurement, and none can add a
//! measurement without a row — the coupling is compile-time, in [`battery::ROWS`].
//!
//! ## What the columns mean, and why there are two uncertainty columns
//!
//! * **Δ/σ** is the disagreement in units of the *published* uncertainty. This is the honest number: 0.02σ is
//!   agreement, 3σ is a problem, and it is what a physicist would quote.
//! * **gate** is the band the row must actually satisfy, which for measured quantities is five times *our*
//!   propagated uncertainty — dominated by the rounding of the inputs we hold, not by the published `ur`.
//!   Printing both is the point: a row can pass its gate and still show a Δ/σ that tells you whether the pass
//!   is meaningful or merely permitted.
//!
//! Where a reference is weak, the row says so in its note and the gate is correspondingly wide. A weak
//! reference reported as agreement is the failure mode `docs/PHYSICS.md` §6 names.

#![no_std]

pub mod battery;
pub mod entanglement;
pub mod gravity;
pub mod hydrogen_molecule;
pub mod matter;
pub mod measures;
pub mod rules;
pub mod spectra;

use battery::Row;
use core::fmt;
use helicity_units::Class;

/// The result of scoring one row.
#[derive(Clone, Copy, Debug)]
pub struct Eval {
    /// Row identifier.
    pub id: &'static str,
    /// What was computed from the model.
    pub computed: f64,
    /// What the dataset says.
    pub published: f64,
    /// Relative difference, `(computed - published) / published`.
    pub rel: f64,
    /// The band this row must meet, relative.
    pub gate: f64,
    /// Relative difference in units of the published one-sigma uncertainty. Zero when the source states none.
    pub over_sigma: f64,
    /// Did it pass?
    pub passed: bool,
}

/// Score one row.
pub fn evaluate(row: &Row) -> Eval {
    let computed = (row.measure)();
    let rel = (computed - row.published) / row.published;
    let passed = match row.class {
        // Bit-exact: a defining constant has no uncertainty, so a difference is a bug rather than a band.
        Class::Exact => computed.to_bits() == row.published.to_bits(),
        _ => helicity_dmath::fabs(rel) <= row.gate_rel,
    };
    let over_sigma = if row.sigma_published_rel > 0.0 {
        rel / row.sigma_published_rel
    } else {
        0.0
    };
    Eval {
        id: row.id,
        computed,
        published: row.published,
        rel,
        gate: row.gate_rel,
        over_sigma,
        passed,
    }
}

/// Aggregate counts for the report's footer, including the T3 budget line that `docs/BLOCKS.md` F10 requires.
#[derive(Clone, Copy, Debug, Default)]
pub struct Summary {
    /// Rows scored.
    pub total: usize,
    /// Rows that passed.
    pub passed: usize,
    /// Rows that failed.
    pub failed: usize,
    /// Metrology rows whose class is `Exact` or `ExactDerived`.
    pub exact: usize,
    /// Metrology rows whose class is `Measured`.
    pub measured: usize,
    /// Rows of the block tables (B1–B3), which carry a gate rather than a class.
    pub block: usize,
    /// Rows whose tier is T3. Must stay a small, published fraction.
    pub speculative: usize,
}

/// Every row outside the metrology battery: the four block tables (B1–B3).
///
/// There are two row types on purpose. A metrology row ([`battery::Row`]) carries a `Class` and a `Tier` because
/// B0's contract is bit-exactness for defining constants; a block row ([`rules::Row`]) carries a `Gate`, because
/// B1 onward compare against measurements with an uncertainty. The cost of that split was that the summary
/// scored one type and the example counted the other, so no single number described the whole table. B9's product
/// is *one* fraction over *every* observable, so [`summarise`] now walks both.
pub fn block_rows() -> impl Iterator<Item = &'static rules::Row> {
    gravity::ROWS
        .iter()
        .chain(spectra::ROWS.iter())
        .chain(entanglement::ROWS.iter())
        .chain(matter::ROWS.iter())
        .chain(hydrogen_molecule::ROWS.iter())
}

/// Score every row, of both kinds.
///
/// `exact` / `measured` describe the metrology battery, where the distinction is bit-exactness. Block rows are
/// counted apart from both: each compares against the published value its `dataset` names, which for some is a
/// measurement and for others a published calculation or another program's result. The `speculative` count is the
/// T3 budget (F10), and it stays a count of metrology rows because only those carry a tier.
pub fn summarise() -> Summary {
    let mut s = Summary::default();
    for row in battery::ROWS {
        let e = evaluate(row);
        s.total += 1;
        if e.passed {
            s.passed += 1;
        } else {
            s.failed += 1;
        }
        match row.class {
            Class::Measured => s.measured += 1,
            _ => s.exact += 1,
        }
        if row.tier == helicity_units::Tier::Speculative {
            s.speculative += 1;
        }
    }
    for row in block_rows() {
        s.total += 1;
        s.block += 1;
        if rules::passes(row) {
            s.passed += 1;
        } else {
            s.failed += 1;
        }
    }
    s
}

/// Write the whole table. `Ok` even when rows fail — the caller decides what a failure means, and the example
/// turns it into an exit code.
pub fn write_report<W: fmt::Write>(w: &mut W) -> fmt::Result {
    const HEAD: &str = "battery - B0 metrology, CODATA 2022, revision pinned per row";
    writeln!(w, "{HEAD}")?;
    writeln!(
        w,
        "{:<16} {:<12} {:<9} {:<3} {:>15} {:>15} {:>8} {:>9}  verdict",
        "id", "quantity", "class", "tier", "published", "computed", "d/sigma", "gate"
    )?;
    for row in battery::ROWS {
        let e = evaluate(row);
        writeln!(
            w,
            "{:<16} {:<12} {:<9} {:<3} {:>15.9e} {:>15.9e} {:>8.2} {:>9.1e}  {}",
            row.id,
            row.quantity,
            match row.class {
                Class::Exact => "exact",
                Class::ExactDerived => "derived",
                Class::Measured => "measured",
            },
            row.tier,
            e.published,
            e.computed,
            e.over_sigma,
            e.gate,
            if e.passed { "pass" } else { "FAIL" }
        )?;
    }
    let s = summarise();
    writeln!(w)?;
    writeln!(
        w,
        "{} rows: {} pass, {} fail  (metrology: {} exact-or-derived, {} measured; B1-B3: {} against \
         published measurements or calculations; T3 budget: {} of {})",
        s.total, s.passed, s.failed, s.exact, s.measured, s.block, s.speculative, s.total
    )?;
    if s.failed > 0 {
        writeln!(w, "\nFAILURES:")?;
        for row in battery::ROWS {
            let e = evaluate(row);
            if !e.passed {
                writeln!(
                    w,
                    "  {} [{}] computed {:.12e}, published {:.12e}, rel {:+.3e}, gate {:.1e}: {}",
                    row.id, row.dataset, e.computed, e.published, e.rel, e.gate, row.note
                )?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::format;
    use std::string::String;

    #[test]
    fn every_row_is_scored_and_the_report_renders() {
        let mut s = String::new();
        write_report(&mut s).expect("report writes");
        assert!(s.contains("B0 metrology"));
        // every row of both kinds, not just the metrology battery
        assert_eq!(
            summarise().total,
            battery::ROWS.len() + block_rows().count()
        );
        assert!(summarise().total > battery::ROWS.len());
    }

    #[test]
    fn the_battery_passes_on_this_machine() {
        // The gate itself. A red build here means a constant, an identity or the arithmetic has moved — which
        // is exactly what B0 is for, because every later block inherits these numbers.
        //
        // A bare count is not a diagnosis: this test used to fail with `left == right` and no hint of which of the
        // fifty rows had moved. It now names each failure with its numbers, because a gate that cannot say what
        // broke sends someone to the report by hand — and the report is the thing being gated.
        let mut failures = String::new();
        for row in block_rows() {
            if !rules::passes(row) {
                let computed = (row.measure)();
                let d = rules::deviation(row);
                failures.push_str(&format!(
                    "\n  {} computed {:.9e} published {:.9e} deviation {:.3e}",
                    row.id, computed, row.published, d
                ));
            }
        }
        for row in battery::ROWS {
            let e = evaluate(row);
            if !e.passed {
                failures.push_str(&format!(
                    "\n  {} computed {:.9e} published {:.9e} deviation {:.3e}",
                    e.id, e.computed, e.published, e.rel
                ));
            }
        }
        assert!(failures.is_empty(), "rows outside their gate:{}", failures);
    }

    #[test]
    fn no_row_is_speculative_yet() {
        // The T3 budget. B0 is metrology: everything on it is measured or exact, by construction. When later
        // blocks add speculative rows this assertion is replaced by a fraction bound, not deleted.
        assert_eq!(summarise().speculative, 0);
    }
}
