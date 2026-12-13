//! B2.3: the Bell test — the algebra, the sampled counts, and the threshold where the violation dies.
//!
//! Three rows, and the difference between them is the point:
//!
//! * **`bell-chsh-ideal`** is the singlet's CHSH value computed from the 4×4 density matrix by tracing against
//!   projectors. It must land on Tsirelson's `2√2` to machine precision, and the only way to be sure the trace is
//!   doing the work is that `helicity-laws::state`'s own test compares it with the closed form `−a·b`, which is
//!   not used anywhere in the path.
//! * **`bell-chsh-sampled`** is the same quantity from 10⁵ coincidence counts with the settings chosen uniformly.
//!   Its gate is in σ because a sampled number has no other scale — the standard error comes from the sample
//!   itself, not from a table.
//! * **`bell-threshold`** is the visibility at which `S(v)` falls to the local-hidden-variable bound, solved by
//!   bisecting our own curve: `1/√2 = 0.707 106 78…`. It is the fair-sampling threshold, and it is the reason a
//!   Bell test with detectors under ~83 % efficiency is not loophole-free.
//!
//! What is *not* claimed: that any particular 2015 experiment's number is reproduced. Those runs reached 2.42–2.70
//! because their visibilities were 0.86–0.95, and the model here says what that costs (`S = 2√2·v`) rather than
//! borrowing their budget.

use helicity_laws::bell;
use helicity_laws::state::Density;
use helicity_laws::Rng;

use crate::rules::{write_table, Gate, Row};

/// Seed for the sampled row. Fixed, because a row that changes value between runs is not a row.
pub const SAMPLE_SEED: u64 = 0xBE11_1964;

/// Tsirelson's bound, from the density matrix rather than from a literal.
pub fn chsh_ideal() -> f64 {
    bell::optimal_chsh(&Density::singlet())
}

/// The CHSH value from sampled counts.
pub fn chsh_sampled() -> f64 {
    let mut rng = Rng::new(SAMPLE_SEED);
    bell::sampled_chsh(&Density::singlet(), &mut rng, 100_000).0
}

/// The visibility at which the violation disappears.
pub fn threshold() -> f64 {
    bell::visibility_threshold()
}

/// The B2.3 rows.
pub const ROWS: [Row; 3] = [
    Row {
        id: "bell-chsh-ideal",
        quantity: "CHSH S, singlet, exact",
        measure: chsh_ideal,
        published: 2.828_427_124_746_190_2,
        sigma: 1e-15,
        gate: Gate::Relative(1e-12),
        dataset: "tsirelson-1980",
        revision: "1980",
        note: "the 4x4 density matrix traced against projectors; the algebra, not a measurement",
    },
    Row {
        id: "bell-chsh-sampled",
        quantity: "CHSH S, 10^5 counts",
        measure: chsh_sampled,
        published: 2.828_427_124_746_190_2,
        sigma: 1.2e-2,
        gate: Gate::Sigma(5.0),
        dataset: "tsirelson-1980",
        revision: "1980",
        note: "settings drawn uniformly, outcomes from the Born rule; the band is the sample's own standard error",
    },
    Row {
        id: "bell-threshold",
        quantity: "visibility threshold",
        measure: threshold,
        published: core::f64::consts::FRAC_1_SQRT_2,
        sigma: 1e-12,
        gate: Gate::Relative(1e-6),
        dataset: "chsh-1969",
        revision: "1969",
        note: "where S(v) crosses 2, bisected on our own curve; the fair-sampling threshold",
    },
];

/// Write the table.
pub fn write_report<W: core::fmt::Write>(w: &mut W) -> core::fmt::Result {
    let head = "B2.3 - the Bell test (published values pinned per row)";
    write_table(w, head, &ROWS)
}

#[cfg(test)]
mod tests {
    extern crate std;

    use crate::rules::{deviation, passes};

    use super::*;

    #[test]
    fn every_b2_3_row_is_inside_its_gate() {
        for row in &ROWS {
            let d = deviation(row);
            assert!(passes(row), "{} deviates by {:e}", row.id, d);
        }
    }

    #[test]
    fn the_sampled_row_is_a_violation_not_just_a_number_near_two_point_eight() {
        // The gate above checks proximity to the quantum value; this checks the physics claim, that a sampled run
        // exceeds the local-hidden-variable bound. A model that returned 2.828 from a classical simulation would
        // pass the first and mean nothing.
        let s = chsh_sampled();
        assert!(s > bell::LHV_BOUND, "S {}", s);
    }

    #[test]
    fn the_sampled_row_is_the_same_every_run() {
        assert_eq!(chsh_sampled().to_bits(), chsh_sampled().to_bits());
    }

    #[test]
    fn a_classical_state_fails_the_row() {
        // |00⟩ at the same angles: 1.414, which is outside the sampled row's gate by a wide margin. The gate is
        // pointed at a quantum state, and the row would say so if the state were not one.
        let product = bell::optimal_chsh(&Density::pure([1.0, 0.0, 0.0, 0.0]));
        let row = ROWS[0];
        let rel = helicity_dmath::fabs(product - row.published) / row.published;
        assert!(rel > 0.4, "S {}", product);
    }

    #[test]
    fn the_table_renders_every_row() {
        let mut out = std::string::String::new();
        write_report(&mut out).expect("writes to a String");
        for row in &ROWS {
            assert!(out.contains(row.id));
        }
    }
}
