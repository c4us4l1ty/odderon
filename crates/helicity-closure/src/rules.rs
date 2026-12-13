//! One table format for every block's published comparisons.
//!
//! B1 introduced this; B2 reuses it rather than growing a second table with the same four columns. A row is a
//! published value, a function that computes the same quantity, a band, and a sentence saying why the band is
//! what it is.
//!
//! The two gate kinds exist because two kinds of row fail differently. A **quantitative** row is judged relative
//! to the published number: 42.98 arcseconds per century, 1.75 arcseconds at the limb. A **null** row is one
//! where the model fixes a parameter at zero — Cassini's γ − 1, the lunar-laser Ġ/G — and a relative gate is
//! meaningless there, because the deviation from zero is 1 by definition. Those rows gate in units of the
//! published uncertainty, which is the only scale the measurement offers.

use core::fmt;

use helicity_dmath::fabs;

/// Which band a row must satisfy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gate {
    /// Pass when the relative deviation is inside this band.
    Relative(f64),
    /// Pass when the deviation is inside this many published standard uncertainties.
    Sigma(f64),
}

/// One row.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// Stable identifier.
    pub id: &'static str,
    /// What physical quantity is being tested.
    pub quantity: &'static str,
    /// The model's value.
    pub measure: fn() -> f64,
    /// The published value.
    pub published: f64,
    /// The published standard uncertainty, which the gate needs even when the published value is zero.
    pub sigma: f64,
    /// The band the row must satisfy.
    pub gate: Gate,
    /// The dataset the published value comes from.
    pub dataset: &'static str,
    /// Its revision or year, so a stale comparison is a compile-time edit rather than a silent drift.
    pub revision: &'static str,
    /// Why the gate is what it is, in one sentence.
    pub note: &'static str,
}

/// The deviation a row is judged on: relative for a quantitative row, in σ for a null row.
pub fn deviation(row: &Row) -> f64 {
    let computed = (row.measure)();
    match row.gate {
        Gate::Relative(_) => {
            if row.published == 0.0 {
                f64::INFINITY
            } else {
                (computed - row.published) / row.published
            }
        }
        Gate::Sigma(_) => {
            if row.sigma == 0.0 {
                f64::INFINITY
            } else {
                (computed - row.published) / row.sigma
            }
        }
    }
}

/// Whether a row is inside its gate.
pub fn passes(row: &Row) -> bool {
    let d = deviation(row);
    match row.gate {
        Gate::Relative(band) => fabs(d) <= band,
        Gate::Sigma(sigmas) => fabs(d) <= sigmas,
    }
}

/// Write a table of rows under a heading, one line each.
pub fn write_table<W: fmt::Write>(w: &mut W, head: &str, rows: &[Row]) -> fmt::Result {
    writeln!(w, "{head}")?;
    for row in rows {
        let computed = (row.measure)();
        let d = deviation(row);
        let verdict = if passes(row) { "pass" } else { "FAIL" };
        writeln!(
            w,
            "{:<18} {:>14.6e} {:>14.6e} {:>8.1e} {}",
            row.id, computed, row.published, d, verdict
        )?;
    }
    Ok(())
}
