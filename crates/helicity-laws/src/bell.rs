//! The Bell test: a CHSH inequality, evaluated on the state and then on sampled counts.
//!
//! Two things are being checked, and they are not the same thing.
//!
//! **The algebra.** For the singlet at the optimal angles the CHSH combination reaches `2√2` — the Tsirelson
//! bound — and the state file's Born rule has to produce it from the density matrix rather than from the closed
//! form `−a·b`, which is the answer it is being tested against.
//!
//! **The statistics.** A real Bell test counts coincidence events, and a count is not a correlation: it is a
//! binomial draw. [`sampled_chsh`] draws settings uniformly and outcomes from the Born rule, and returns `S` with
//! the standard error the sample itself implies — so the gate in `helicity-closure` can be stated in σ, which is
//! the only scale a sampled number has.
//!
//! **The threshold.** Weakening the state with visibility `v` weakens `S` linearly, and the violation dies at
//! `v = 1/√2`. That is solved here by bisecting our own `S(v)` curve, not quoted: it is the fair-sampling
//! threshold, the reason a Bell test with detectors below ~83 % efficiency is not a loophole-free one.

use core::f64::consts::PI;

use helicity_dmath::{fabs, sqrt};

use crate::rng::Rng;
use crate::state::Density;

/// The local-hidden-variable bound (Bell 1964; CHSH 1969): no such model exceeds 2.
pub const LHV_BOUND: f64 = 2.0;

/// The Tsirelson bound, `2√2`: where quantum mechanics stops.
pub fn tsirelson() -> f64 {
    2.0 * sqrt(2.0)
}

/// The four measurement angles that maximise the violation: `a = 0`, `a′ = π/2`, `b = π/4`, `b′ = 3π/4`.
pub const ANGLES: [f64; 4] = [0.0, PI / 2.0, PI / 4.0, 3.0 * PI / 4.0];

/// The two-qubit correlation `E(a, b) = Σ sₐ s_b P(sₐ, s_b)`.
pub fn correlator(rho: &Density, a: f64, b: f64) -> f64 {
    rho.probability(a, 1.0, b, 1.0) + rho.probability(a, -1.0, b, -1.0)
        - rho.probability(a, 1.0, b, -1.0)
        - rho.probability(a, -1.0, b, 1.0)
}

/// `|E(a,b) − E(a,b′) + E(a′,b) + E(a′,b′)|`.
pub fn chsh(rho: &Density, a: f64, ap: f64, b: f64, bp: f64) -> f64 {
    fabs(
        correlator(rho, a, b) - correlator(rho, a, bp)
            + correlator(rho, ap, b)
            + correlator(rho, ap, bp),
    )
}

/// The CHSH combination at [`ANGLES`].
pub fn optimal_chsh(rho: &Density) -> f64 {
    chsh(rho, ANGLES[0], ANGLES[1], ANGLES[2], ANGLES[3])
}

/// The visibility at which the violation disappears, solved by bisecting `S(v)` against [`LHV_BOUND`].
///
/// `S(v)` is *increasing* in `v`, so a value above the bound puts the crossing below it: the bracket closes on
/// `hi`. Getting that branch backwards walks the interval to `v = 1` and reports a threshold of one — which is
/// not a threshold at all, and would have been the answer if the test below did not exist.
pub fn visibility_threshold() -> f64 {
    let mut lo = 0.5;
    let mut hi = 1.0;
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if optimal_chsh(&Density::singlet().with_visibility(mid)) > LHV_BOUND {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Draw `events` coincidence counts with the settings chosen uniformly, and return `S` with its standard error.
///
/// The uniform choice of settings is the fair-sampling assumption written down: a run that cannot choose its
/// settings uniformly is not the experiment this models.
pub fn sampled_chsh(rho: &Density, rng: &mut Rng, events: usize) -> (f64, f64) {
    let mut table = [[0.0; 4]; 4];
    for (k, pair) in [
        (ANGLES[0], ANGLES[2]),
        (ANGLES[0], ANGLES[3]),
        (ANGLES[1], ANGLES[2]),
        (ANGLES[1], ANGLES[3]),
    ]
    .iter()
    .enumerate()
    {
        table[k][0] = rho.probability(pair.0, 1.0, pair.1, 1.0);
        table[k][1] = rho.probability(pair.0, 1.0, pair.1, -1.0);
        table[k][2] = rho.probability(pair.0, -1.0, pair.1, 1.0);
        table[k][3] = rho.probability(pair.0, -1.0, pair.1, -1.0);
    }

    let mut counts = [[0usize; 4]; 4];
    for _ in 0..events {
        let mut k = (rng.next_f64() * 4.0) as usize;
        if k > 3 {
            k = 3;
        }
        let u = rng.next_f64();
        let mut acc = 0.0;
        let mut pick = 3;
        for (i, p) in table[k].iter().enumerate() {
            acc += *p;
            if u < acc {
                pick = i;
                break;
            }
        }
        counts[k][pick] += 1;
    }

    let mut e = [0.0; 4];
    let mut var = 0.0;
    for (k, row) in counts.iter().enumerate() {
        let n: usize = row.iter().sum();
        let nf = n as f64;
        e[k] = (row[0] as f64 - row[1] as f64 - row[2] as f64 + row[3] as f64) / nf;
        var += (1.0 - e[k] * e[k]) / nf;
    }
    let s = fabs(e[0] - e[1] + e[2] + e[3]);
    (s, sqrt(var))
}

#[cfg(test)]
mod tests {
    extern crate std;

    use helicity_dmath::fabs;

    use super::*;

    #[test]
    fn the_singlet_reaches_the_tsirelson_bound() {
        let s = optimal_chsh(&Density::singlet());
        assert!(fabs(s - tsirelson()) / tsirelson() < 1e-12, "S {}", s);
        assert!(s > LHV_BOUND);
    }

    #[test]
    fn the_product_state_cannot_violate_the_inequality() {
        // |00⟩: a classical state, and the CHSH combination comes nowhere near 2. Without this the first test
        // would only show that the code can reach a number, not that the number distinguishes anything.
        let s = optimal_chsh(&Density::pure([1.0, 0.0, 0.0, 0.0]));
        assert!(s <= LHV_BOUND + 1e-12, "S {}", s);
    }

    #[test]
    fn the_threshold_is_one_over_root_two() {
        let v = visibility_threshold();
        assert!(fabs(v - 1.0 / sqrt(2.0)) < 1e-9, "threshold {}", v);
        // And it is a *crossing*, not an end point of the bracket: both sides must disagree with the bound.
        assert!(optimal_chsh(&Density::singlet().with_visibility(v - 0.01)) < LHV_BOUND);
        assert!(optimal_chsh(&Density::singlet().with_visibility(v + 0.01)) > LHV_BOUND);
    }

    #[test]
    fn the_visibility_scales_the_violation_linearly() {
        for v in [0.6, 0.8, 0.95] {
            let s = optimal_chsh(&Density::singlet().with_visibility(v));
            assert!(fabs(s - tsirelson() * v) < 1e-12, "v {} S {}", v, s);
        }
    }

    #[test]
    fn the_sampled_chsh_agrees_with_the_state() {
        let mut rng = Rng::new(0xBE11_1964);
        let (s, se) = sampled_chsh(&Density::singlet(), &mut rng, 100_000);
        // The sampled value must sit inside five of its own standard errors of the state's value, and must still
        // be a violation: both halves matter, so both are asserted.
        assert!(fabs(s - tsirelson()) < 5.0 * se, "S {} se {}", s, se);
        assert!(s > LHV_BOUND, "S {}", s);
    }

    #[test]
    fn the_sample_is_reproducible_from_its_seed() {
        let a = sampled_chsh(&Density::singlet(), &mut Rng::new(3), 1000);
        let b = sampled_chsh(&Density::singlet(), &mut Rng::new(3), 1000);
        assert_eq!(a.0.to_bits(), b.0.to_bits());
    }

    #[test]
    fn the_sampled_state_violates_only_when_the_state_does() {
        // v = 0.5 is below the threshold. The sampled S must not exceed 2 beyond its own error bar.
        let mut rng = Rng::new(0x00DE_AD0B);
        let (s, se) = sampled_chsh(&Density::singlet().with_visibility(0.5), &mut rng, 100_000);
        assert!(s < LHV_BOUND + 3.0 * se, "S {} se {}", s, se);
    }
}
