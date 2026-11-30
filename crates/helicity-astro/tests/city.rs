//! Block 18 tests: the city is the quest board — contract generation (§11.1). The contract
//! generation rule is the kernel's: deterministic from a seed and the company's economic state,
//! modulated by the company's path ("real economics"), priced by the kernel's price model, and
//! arriving through a channel derived from the contract's own properties.

use helicity_astro::city::{
    city_design_hash, contract_generate, ContractChannel, CITY_MAX_CONTRACTS, DV_CENTRE_KM_S,
    MASS_CENTRE_KG, PHONE_PRICE_THRESHOLD_MCU, PHONE_RISK_THRESHOLD, WINDOW_CENTRE_DAYS,
};
use helicity_astro::mission::contract_price;

// The company path codes (Block 16's CompanyPath ABI codes).
const ROCKET_COMPANY: u32 = 0;
const BACKYARD_SHED: u32 = 1;
const FREELANCER: u32 = 2;
const PIRATE: u32 = 3;

#[test]
fn a_valid_path_generates_a_contract() {
    // A valid path code and a seed produce a contract that is not refused.
    let c = contract_generate(42, ROCKET_COMPANY);
    assert!(!c.is_refused(), "a valid seed and path must not refuse");
}

#[test]
fn an_invalid_path_refuses() {
    // An invalid company path code is a refusal — no contract for an unknown company.
    for bad in [4u32, 99, u32::MAX] {
        let c = contract_generate(42, bad);
        assert!(c.is_refused(), "path code {bad} must refuse");
    }
}

#[test]
fn generation_is_deterministic() {
    // The same seed and path give the same contract on every call — the P3 replay claim.
    let a = contract_generate(12345, ROCKET_COMPANY);
    let b = contract_generate(12345, ROCKET_COMPANY);
    assert_eq!(a.dv_km_s, b.dv_km_s);
    assert_eq!(a.mass_kg, b.mass_kg);
    assert_eq!(a.risk, b.risk);
    assert_eq!(a.window_days, b.window_days);
    assert_eq!(a.price_mcu, b.price_mcu);
    assert_eq!(a.channel, b.channel);
}

#[test]
fn different_seeds_give_different_contracts() {
    // "Infinite without being random nonsense": different seeds produce different contracts.
    let a = contract_generate(1, ROCKET_COMPANY);
    let b = contract_generate(2, ROCKET_COMPANY);
    // The contracts differ in at least one parameter (they will, for these seeds).
    let differs = a.dv_km_s != b.dv_km_s
        || a.mass_kg != b.mass_kg
        || a.risk != b.risk
        || a.window_days != b.window_days;
    assert!(differs, "different seeds must produce different contracts");
}

#[test]
fn the_price_is_the_kernels_price_model() {
    // The contract's price is the kernel's contract_price on its own parameters — the page
    // computes no price of its own (§12.1).
    let c = contract_generate(777, ROCKET_COMPANY);
    assert!(!c.is_refused());
    let expected = contract_price(c.dv_km_s, c.mass_kg, c.risk, c.window_days);
    assert_eq!(
        c.price_mcu, expected,
        "the price must be the kernel's price model"
    );
}

#[test]
fn the_parameters_are_around_the_reference_point() {
    // For a rocket company (no modulation), the parameters are drawn from ranges around the
    // price model's reference point — the same constants that price a contract.
    let c = contract_generate(42, ROCKET_COMPANY);
    assert!(!c.is_refused());
    // Δv within [centre − 3, centre + 3] km/s (the standard half-width).
    assert!(c.dv_km_s >= DV_CENTRE_KM_S - 3.0 && c.dv_km_s <= DV_CENTRE_KM_S + 3.0);
    // Mass within [centre − 200, centre + 200] kg.
    assert!(c.mass_kg >= MASS_CENTRE_KG - 200.0 && c.mass_kg <= MASS_CENTRE_KG + 200.0);
    // Window within [centre − 15, centre + 15] days.
    assert!(
        c.window_days >= WINDOW_CENTRE_DAYS - 15.0 && c.window_days <= WINDOW_CENTRE_DAYS + 15.0
    );
    // Risk in [0, 1].
    assert!(c.risk >= 0.0 && c.risk <= 1.0);
}

#[test]
fn the_risk_is_clamped_to_unit() {
    // Risk is always in [0, 1], even for a pirate (whose risk centre is 2.0 × 0.4 = 0.8, and
    // whose range extends above 1.0 — clamped back).
    for seed in 0..20u64 {
        let c = contract_generate(seed, PIRATE);
        if !c.is_refused() {
            assert!(
                c.risk >= 0.0 && c.risk <= 1.0,
                "risk must be in [0, 1] for seed {seed}"
            );
        }
    }
}

#[test]
fn a_pirate_gets_higher_dv_than_a_shed() {
    // "Real economics": the company's path modulates the work. A pirate's contracts are larger
    // (higher Δv) than a shed's, on average. Over many seeds the pirate's mean Δv exceeds the
    // shed's.
    let mut pirate_sum = 0.0;
    let mut shed_sum = 0.0;
    for seed in 0..64u64 {
        pirate_sum += contract_generate(seed, PIRATE).dv_km_s;
        shed_sum += contract_generate(seed, BACKYARD_SHED).dv_km_s;
    }
    assert!(
        pirate_sum > shed_sum,
        "a pirate's mean Δv ({pirate_sum}) must exceed a shed's ({shed_sum})"
    );
}

#[test]
fn a_shed_gets_lower_risk_than_a_pirate() {
    // A shed's jobs are safer; a pirate's are riskier. Over many seeds the pirate's mean risk
    // exceeds the shed's.
    let mut pirate_sum = 0.0;
    let mut shed_sum = 0.0;
    for seed in 0..64u64 {
        pirate_sum += contract_generate(seed, PIRATE).risk;
        shed_sum += contract_generate(seed, BACKYARD_SHED).risk;
    }
    assert!(
        pirate_sum > shed_sum,
        "a pirate's mean risk ({pirate_sum}) must exceed a shed's ({shed_sum})"
    );
}

#[test]
fn a_freelancer_gets_tighter_windows() {
    // A freelancer's contracts have tighter windows (the window multiplier is below 1.0).
    let mut freelancer_sum = 0.0;
    let mut company_sum = 0.0;
    for seed in 0..64u64 {
        freelancer_sum += contract_generate(seed, FREELANCER).window_days;
        company_sum += contract_generate(seed, ROCKET_COMPANY).window_days;
    }
    assert!(
        freelancer_sum < company_sum,
        "a freelancer's mean window ({freelancer_sum}) must be tighter than a company's ({company_sum})"
    );
}

#[test]
fn channel_codes_are_stable() {
    // The four arrival channels have stable ABI codes (§11.1).
    assert_eq!(ContractChannel::Paper.code(), 0);
    assert_eq!(ContractChannel::Phone.code(), 1);
    assert_eq!(ContractChannel::Gate.code(), 2);
    assert_eq!(ContractChannel::Bulletin.code(), 3);
}

#[test]
fn a_high_value_contract_arrives_by_phone() {
    // A contract whose price is at or above the phone threshold arrives by phone call — a
    // personal call for a big job. A pirate's contracts are large enough to clear the threshold
    // for at least some seeds.
    let mut phone_found = false;
    for seed in 0..64u64 {
        let c = contract_generate(seed, PIRATE);
        if !c.is_refused() && c.price_mcu >= PHONE_PRICE_THRESHOLD_MCU {
            assert_eq!(c.channel, ContractChannel::Phone);
            phone_found = true;
        }
    }
    assert!(phone_found, "a high-value contract must arrive by phone");
}

#[test]
fn a_high_risk_contract_arrives_by_phone() {
    // A contract whose risk is at or above the phone threshold arrives by phone call — a personal
    // call for a dangerous job.
    let mut phone_found = false;
    for seed in 0..64u64 {
        let c = contract_generate(seed, PIRATE);
        if !c.is_refused() && c.risk >= PHONE_RISK_THRESHOLD {
            assert_eq!(c.channel, ContractChannel::Phone);
            phone_found = true;
        }
    }
    assert!(phone_found, "a high-risk contract must arrive by phone");
}

#[test]
fn the_channel_is_one_of_the_four() {
    // Every generated contract arrives through one of the four §11.1 channels.
    for seed in 0..32u64 {
        for path in [ROCKET_COMPANY, BACKYARD_SHED, FREELANCER, PIRATE] {
            let c = contract_generate(seed, path);
            if !c.is_refused() {
                match c.channel {
                    ContractChannel::Paper
                    | ContractChannel::Phone
                    | ContractChannel::Gate
                    | ContractChannel::Bulletin => {}
                }
            }
        }
    }
}

#[test]
fn the_channel_is_deterministic() {
    // The channel is derived from the contract, so it is as deterministic as the contract itself.
    let a = contract_generate(999, FREELANCER);
    let b = contract_generate(999, FREELANCER);
    assert_eq!(a.channel, b.channel);
}

#[test]
fn the_contract_cap_supports_a_batch() {
    // The ABI cap is a positive, usable bound: generating up to the cap produces valid contracts.
    let mut generated = 0;
    for seed in 0..CITY_MAX_CONTRACTS as u64 {
        if !contract_generate(seed, ROCKET_COMPANY).is_refused() {
            generated += 1;
        }
    }
    assert!(
        generated > 0,
        "the cap must support at least one valid contract"
    );
}

#[test]
fn the_risk_centre_is_in_unit() {
    // The reference risk centre is in [0, 1]: the mean risk of generated contracts (drawn around
    // the centre and clamped to [0, 1]) is in [0, 1].
    let mut sum = 0.0;
    let n = 64u64;
    for seed in 0..n {
        sum += contract_generate(seed, ROCKET_COMPANY).risk;
    }
    let mean = sum / n as f64;
    assert!(
        (0.0..=1.0).contains(&mean),
        "the mean risk ({mean}) must be in [0, 1]"
    );
}

#[test]
fn the_design_hash_is_stable() {
    // The design hash is deterministic — the same constants give the same hash on every call.
    assert_eq!(city_design_hash(), city_design_hash());
}

#[test]
fn the_design_hash_matches_the_pinned_value() {
    // The design hash is pinned so a contract generated under different catalog ranges,
    // modulation, or channel rules is detectable.
    assert_eq!(city_design_hash(), 0x4689_846d_2788_fb8d);
}

#[test]
fn the_design_hash_is_a_u64() {
    // The design hash is a u64 (non-zero, since the constants are mixed in).
    let h = city_design_hash();
    assert_ne!(h, 0);
}

#[test]
fn seed_zero_is_valid() {
    // A seed of 0 is a valid seed — it generates a contract like any other. The only refusal is
    // an invalid path code, not a seed value.
    let c = contract_generate(0, ROCKET_COMPANY);
    assert!(!c.is_refused(), "seed 0 must be a valid seed");
}

#[test]
fn every_path_generates_non_refused_contracts() {
    // For every valid path, most seeds produce a non-refused contract (the price model rarely
    // refuses on these ranges).
    for path in [ROCKET_COMPANY, BACKYARD_SHED, FREELANCER, PIRATE] {
        let non_refused = (0..32u64)
            .filter(|&s| !contract_generate(s, path).is_refused())
            .count();
        assert!(
            non_refused >= 30,
            "path {path} refused too many seeds ({non_refused}/32)"
        );
    }
}
