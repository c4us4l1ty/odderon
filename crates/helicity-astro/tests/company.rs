//! Block 16 tests: the company balance sheet and the bankruptcy ending (§12.2). The running
//! balance of the missions' margins, the bankruptcy a negative balance is, and the recovery path
//! — the backyard shed, the freelancer, the pirate.

use helicity_astro::company::{
    company_balance, company_design_hash, company_state, CompanyPath, FREELANCER_DEBT_LIMIT_MCU,
    SHED_DEBT_LIMIT_MCU,
};

/// The reference margin log: three missions' balance sheets. The company balance is their sum — a
/// fold, in the kernel, not a page-side total.
const REF_MARGINS: [f64; 3] = [23_414.04, -10_997.08, 50_000.0];

/// The sum of the reference margins, computed independently.
const REF_BALANCE: f64 = 62_416.96;

/// A bankrupt company's balance, deep enough for the freelancer path: debt above the shed limit
/// but at or below the freelancer limit.
const BANKRUPT_FREELANCER: f64 = -(SHED_DEBT_LIMIT_MCU + 1.0);

/// A bankrupt company's balance, deep enough for the pirate path: debt above the freelancer limit.
const BANKRUPT_PIRATE: f64 = -(FREELANCER_DEBT_LIMIT_MCU + 1.0);

#[test]
fn balance_is_the_sum_of_the_margins() {
    // The balance is the running sum of the missions' margins — the kernel's fold, not a
    // page-side total.
    let balance = company_balance(&REF_MARGINS);
    assert_eq!(balance, REF_BALANCE);
}

#[test]
fn balance_of_an_empty_log_is_zero() {
    // A company that has flown nothing has neither profit nor debt.
    assert_eq!(company_balance(&[]), 0.0);
}

#[test]
fn balance_refuses_a_non_finite_margin() {
    // A poisoned margin poisons the balance: NaN, not a partial sum.
    let margins = [100.0, f64::NAN, 200.0];
    assert!(company_balance(&margins).is_nan());
    assert!(company_balance(&[f64::NAN]).is_nan());
    assert!(company_balance(&[f64::INFINITY]).is_nan());
}

#[test]
fn balance_refuses_an_overflow() {
    // Two huge margins sum past the finite range: a refusal, not an infinite balance.
    let margins = [1e308, 1e308];
    assert!(company_balance(&margins).is_nan());
}

#[test]
fn balance_is_deterministic() {
    // The same margins give the same balance on every call — the P3 replay claim.
    assert_eq!(company_balance(&REF_MARGINS), company_balance(&REF_MARGINS));
}

#[test]
fn a_solvent_company_is_the_rocket_company() {
    // A non-negative balance is solvent: the company path, not bankrupt.
    let st = company_state(REF_BALANCE).expect("a finite balance has a state");
    assert_eq!(st.path, CompanyPath::RocketCompany);
    assert!(!st.bankrupt);
    // Exactly zero is solvent too — the boundary between debt and no debt.
    let zero = company_state(0.0).expect("zero is a finite balance");
    assert_eq!(zero.path, CompanyPath::RocketCompany);
    assert!(!zero.bankrupt);
}

#[test]
fn a_negative_balance_is_bankrupt() {
    // The bankruptcy itself: any negative balance is bankrupt, whatever the path.
    let st = company_state(-1.0).expect("a finite balance has a state");
    assert!(st.bankrupt);
}

#[test]
fn the_shallowest_debt_is_the_backyard_shed() {
    // Debt at or below the shed limit: the backyard shed, the most recoverable path.
    let st = company_state(-1.0).expect("a finite balance has a state");
    assert_eq!(st.path, CompanyPath::BackyardShed);
    // The shed limit itself is the shed.
    let at_limit = company_state(-SHED_DEBT_LIMIT_MCU).expect("a finite balance has a state");
    assert_eq!(at_limit.path, CompanyPath::BackyardShed);
    assert!(at_limit.bankrupt);
}

#[test]
fn a_deeper_debt_is_the_freelancer() {
    // Debt above the shed limit but at or below the freelancer limit: the freelancer.
    let st = company_state(BANKRUPT_FREELANCER).expect("a finite balance has a state");
    assert_eq!(st.path, CompanyPath::Freelancer);
    assert!(st.bankrupt);
    // The freelancer limit itself is the freelancer.
    let at_limit = company_state(-FREELANCER_DEBT_LIMIT_MCU).expect("a finite balance has a state");
    assert_eq!(at_limit.path, CompanyPath::Freelancer);
}

#[test]
fn the_deepest_debt_is_the_pirate() {
    // Debt above the freelancer limit: the pirate, the most desperate path.
    let st = company_state(BANKRUPT_PIRATE).expect("a finite balance has a state");
    assert_eq!(st.path, CompanyPath::Pirate);
    assert!(st.bankrupt);
}

#[test]
fn recovery_returns_to_the_company() {
    // §12.2: bankruptcy is recoverable. A company that was bankrupt and flew profitable missions
    // again is back on the company path — having kept its knowledge and its Akashi, which is the
    // point: the recovery is a function of the balance, not a reset of the record.
    let recovered = company_state(REF_BALANCE).expect("a finite balance has a state");
    assert_eq!(recovered.path, CompanyPath::RocketCompany);
    assert!(!recovered.bankrupt);
}

#[test]
fn a_non_finite_balance_refuses_the_state() {
    // A poisoned balance has no state: None, not a default path.
    assert!(company_state(f64::NAN).is_none());
    assert!(company_state(f64::INFINITY).is_none());
}

#[test]
fn the_path_codes_and_names_round_trip() {
    // The ABI codes are stable and distinct, and each path has a name.
    let all = [
        CompanyPath::RocketCompany,
        CompanyPath::BackyardShed,
        CompanyPath::Freelancer,
        CompanyPath::Pirate,
    ];
    for p in all {
        assert!(p.code() < 4);
        assert!(!p.name().is_empty());
    }
    // The codes are distinct — the ABI's path code is unambiguous.
    let mut codes = [all[0].code(), all[1].code(), all[2].code(), all[3].code()];
    codes.sort_unstable();
    for w in codes.windows(2) {
        assert_ne!(w[0], w[1]);
    }
}

#[test]
fn the_state_is_deterministic() {
    // The same balance gives the same state on every call.
    let a = company_state(BANKRUPT_FREELANCER).expect("a finite balance has a state");
    let b = company_state(BANKRUPT_FREELANCER).expect("a finite balance has a state");
    assert_eq!(a, b);
}

#[test]
fn the_design_hash_pins_the_tiers() {
    // The hash is a pure function of the pinned debt tiers and the margin cap; pinning the value
    // means a change to any tier or cap changes the hash and fails this assertion. A runtime
    // function call compared to a literal, not a constant-folded assertion.
    assert_eq!(company_design_hash(), 0x1feb_e898_6c0d_7cb7);
    // Deterministic across calls.
    assert_eq!(company_design_hash(), company_design_hash());
}
