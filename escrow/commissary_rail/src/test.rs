//! Unit tests for the Commissary Rail contract.
//!
//! Every test builds a fresh `Setup`: an initialized contract, a Stellar
//! Asset Contract token, one facility ("Demo County Facility"), one enrolled
//! resident ("RES-1042") and one approved, funded sender. All data is fake.

#![cfg(test)]
extern crate std;

use super::*;
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, AuthorizedFunction, AuthorizedInvocation, Events as _, Ledger as _},
    token::{StellarAssetClient, TokenClient},
    vec, Address, Env, IntoVal, String, Symbol, TryFromVal, Val,
};

/// One XLM in stroops.
const XLM: i128 = 10_000_000;
const FEE_BPS: u32 = 50; // 0.5%
const TIMEOUT_LEDGERS: u32 = 100;
const MAX_DEPOSIT: i128 = 300 * XLM;
const WEEKLY_CAP: i128 = 500 * XLM;
const SENDER_FUNDS: i128 = 10_000 * XLM;
const START_TIME: u64 = 1_767_000_000;
const START_LEDGER: u32 = 1_000;

/// What a generated `try_*` client method returns for a fn without a declared error type.
type TryResult<T> =
    Result<Result<T, soroban_sdk::Error>, Result<soroban_sdk::Error, soroban_sdk::InvokeError>>;

/// `((name, deposit_id), (amount, fee, facility, resident_id))`.
type DecodedEvent = ((Symbol, u64), (i128, i128, Address, String));

/// Assert that a `try_*` client call failed with the given contract error.
macro_rules! assert_contract_err {
    ($result:expr, $err:expr) => {
        assert_eq!($result, Err(Ok(soroban_sdk::Error::from($err))))
    };
}

struct Setup<'a> {
    env: Env,
    contract: Address,
    client: CommissaryRailClient<'a>,
    token: TokenClient<'a>,
    token_admin: StellarAssetClient<'a>,
    admin: Address,
    fee_to: Address,
    facility: Address,
    settlement: Address,
    sender: Address,
    resident_id: String,
}

impl<'a> Setup<'a> {
    /// Contract deployed but not initialized.
    fn bare() -> (Env, Address, CommissaryRailClient<'a>) {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = START_TIME;
            li.sequence_number = START_LEDGER;
        });
        let contract = env.register(CommissaryRail, ());
        let client = CommissaryRailClient::new(&env, &contract);
        (env, contract, client)
    }

    /// Fully wired demo: init, one facility, one resident, one approved sender.
    fn new() -> Self {
        Self::with_fee(FEE_BPS)
    }

    fn with_fee(fee_bps: u32) -> Self {
        let (env, contract, client) = Self::bare();

        let issuer = Address::generate(&env);
        let sac = env.register_stellar_asset_contract_v2(issuer);
        let token = TokenClient::new(&env, &sac.address());
        let token_admin = StellarAssetClient::new(&env, &sac.address());

        let admin = Address::generate(&env);
        let fee_to = Address::generate(&env);
        let facility = Address::generate(&env);
        let settlement = Address::generate(&env);
        let sender = Address::generate(&env);
        let resident_id = String::from_str(&env, "RES-1042");

        client.init(&admin, &sac.address(), &fee_bps, &fee_to, &TIMEOUT_LEDGERS);
        client.register_facility(
            &facility,
            &String::from_str(&env, "Demo County Facility"),
            &settlement,
            &MAX_DEPOSIT,
            &WEEKLY_CAP,
        );
        client.enroll_resident(&facility, &resident_id, &String::from_str(&env, "R. Demo"));
        client.approve_sender(&facility, &resident_id, &sender);
        token_admin.mint(&sender, &SENDER_FUNDS);

        Setup {
            env,
            contract,
            client,
            token,
            token_admin,
            admin,
            fee_to,
            facility,
            settlement,
            sender,
            resident_id,
        }
    }

    fn memo(&self) -> String {
        String::from_str(&self.env, "Happy birthday")
    }

    fn deposit(&self, amount: i128) -> u64 {
        self.client.deposit(
            &self.sender,
            &self.facility,
            &self.resident_id,
            &amount,
            &self.memo(),
        )
    }

    fn try_deposit(&self, amount: i128) -> TryResult<u64> {
        self.client.try_deposit(
            &self.sender,
            &self.facility,
            &self.resident_id,
            &amount,
            &self.memo(),
        )
    }

    fn advance_ledgers(&self, ledgers: u32) {
        self.env
            .ledger()
            .with_mut(|li| li.sequence_number += ledgers);
    }

    fn advance_seconds(&self, seconds: u64) {
        self.env.ledger().with_mut(|li| li.timestamp += seconds);
    }

    fn escrow_balance(&self) -> i128 {
        self.token.balance(&self.contract)
    }

    /// Events this contract emitted in the most recent invocation (any later
    /// call, views included, replaces them), decoded as
    /// `(name, id)` topics and `(amount, fee, facility, resident_id)` data.
    fn last_events(&self) -> std::vec::Vec<DecodedEvent> {
        self.env
            .events()
            .all()
            .iter()
            .filter(|(addr, _, _)| *addr == self.contract)
            .map(|(_, topics, data)| {
                let topics = <(Symbol, u64)>::try_from_val(&self.env, &topics.to_val()).unwrap();
                let data = <(i128, i128, Address, String)>::try_from_val(
                    &self.env,
                    &first_four(&self.env, data),
                )
                .unwrap();
                (topics, data)
            })
            .collect()
    }
}

/// The first four elements of an event's data vector (the standard fields).
fn first_four(env: &Env, data: Val) -> Val {
    let v = soroban_sdk::Vec::<Val>::try_from_val(env, &data).unwrap();
    v.slice(0..4).to_val()
}

// ----------------------------------------------------------------------
// init
// ----------------------------------------------------------------------

#[test]
fn init_stores_config() {
    let s = Setup::new();
    let c = s.client.get_config();
    assert_eq!(c.admin, s.admin);
    assert_eq!(c.token, s.token.address);
    assert_eq!(c.fee_bps, FEE_BPS);
    assert_eq!(c.fee_to, s.fee_to);
    assert_eq!(c.timeout_ledgers, TIMEOUT_LEDGERS);
    assert_eq!(c.next_id, FIRST_DEPOSIT_ID);
}

#[test]
fn init_only_once() {
    let s = Setup::new();
    let r = s
        .client
        .try_init(&s.admin, &s.token.address, &0, &s.fee_to, &TIMEOUT_LEDGERS);
    assert_contract_err!(r, Error::AlreadyInit);
}

#[test]
fn init_fee_bounds() {
    let (env, _, client) = Setup::bare();
    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    let r = client.try_init(&admin, &token, &(MAX_FEE_BPS + 1), &admin, &TIMEOUT_LEDGERS);
    assert_contract_err!(r, Error::BadFee);

    // Exactly the maximum is allowed.
    client.init(&admin, &token, &MAX_FEE_BPS, &admin, &TIMEOUT_LEDGERS);
    assert_eq!(client.get_config().fee_bps, MAX_FEE_BPS);
}

#[test]
fn calls_before_init_fail() {
    let (env, _, client) = Setup::bare();
    let a = Address::generate(&env);
    assert_contract_err!(client.try_get_config(), Error::NotInit);
    assert_contract_err!(client.try_quote(&XLM), Error::NotInit);
    let r = client.try_register_facility(
        &a,
        &String::from_str(&env, "Demo County Facility"),
        &a,
        &MAX_DEPOSIT,
        &WEEKLY_CAP,
    );
    assert_contract_err!(r, Error::NotInit);
}

// ----------------------------------------------------------------------
// facilities and residents
// ----------------------------------------------------------------------

#[test]
fn register_facility_stores_record() {
    let s = Setup::new();
    let f = s.client.get_facility(&s.facility);
    assert_eq!(f.name, String::from_str(&s.env, "Demo County Facility"));
    assert_eq!(f.operator, s.facility);
    assert_eq!(f.settlement, s.settlement);
    assert_eq!(f.max_deposit, MAX_DEPOSIT);
    assert_eq!(f.weekly_cap, WEEKLY_CAP);
    assert!(f.active);
}

#[test]
fn register_facility_rejects_duplicates_and_bad_limits() {
    let s = Setup::new();
    let name = String::from_str(&s.env, "Demo County Facility");
    let r = s.client.try_register_facility(
        &s.facility,
        &name,
        &s.settlement,
        &MAX_DEPOSIT,
        &WEEKLY_CAP,
    );
    assert_contract_err!(r, Error::Exists);

    let other = Address::generate(&s.env);
    let r = s
        .client
        .try_register_facility(&other, &name, &s.settlement, &0, &WEEKLY_CAP);
    assert_contract_err!(r, Error::BadAmount);
    let r = s
        .client
        .try_register_facility(&other, &name, &s.settlement, &MAX_DEPOSIT, &-1);
    assert_contract_err!(r, Error::BadAmount);
}

#[test]
fn unknown_facility_fails() {
    let s = Setup::new();
    let stranger = Address::generate(&s.env);
    assert_contract_err!(s.client.try_get_facility(&stranger), Error::NoFacility);
    let r = s.client.try_enroll_resident(
        &stranger,
        &s.resident_id,
        &String::from_str(&s.env, "R. Demo"),
    );
    assert_contract_err!(r, Error::NoFacility);
}

#[test]
fn enroll_resident_stores_record() {
    let s = Setup::new();
    let r = s.client.get_resident(&s.facility, &s.resident_id);
    assert_eq!(r.facility, s.facility);
    assert_eq!(r.resident_id, s.resident_id);
    assert_eq!(r.display, String::from_str(&s.env, "R. Demo"));
    assert_eq!(r.total_credited, 0);
    assert_eq!(r.week_start, START_TIME);
    assert_eq!(r.week_total, 0);
    assert!(r.active);

    let dup = s.client.try_enroll_resident(
        &s.facility,
        &s.resident_id,
        &String::from_str(&s.env, "Again"),
    );
    assert_contract_err!(dup, Error::Exists);
}

#[test]
fn unknown_resident_fails() {
    let s = Setup::new();
    let nobody = String::from_str(&s.env, "RES-0000");
    assert_contract_err!(
        s.client.try_get_resident(&s.facility, &nobody),
        Error::NoResident
    );
    assert_contract_err!(
        s.client.try_approve_sender(&s.facility, &nobody, &s.sender),
        Error::NoResident
    );
    let r = s
        .client
        .try_deposit(&s.sender, &s.facility, &nobody, &XLM, &s.memo());
    assert_contract_err!(r, Error::NoResident);
}

#[test]
fn approve_and_revoke_sender() {
    let s = Setup::new();
    let cousin = Address::generate(&s.env);
    assert!(!s.client.is_approved(&s.facility, &s.resident_id, &cousin));

    s.client
        .approve_sender(&s.facility, &s.resident_id, &cousin);
    assert!(s.client.is_approved(&s.facility, &s.resident_id, &cousin));

    s.client.revoke_sender(&s.facility, &s.resident_id, &cousin);
    assert!(!s.client.is_approved(&s.facility, &s.resident_id, &cousin));

    // Revoking someone who was never approved is a no-op.
    s.client.revoke_sender(&s.facility, &s.resident_id, &cousin);
}

#[test]
fn inactive_facility_and_resident_block_deposits() {
    let s = Setup::new();

    s.client
        .set_resident_active(&s.facility, &s.resident_id, &false);
    assert_contract_err!(s.try_deposit(XLM), Error::NoResident);
    s.client
        .set_resident_active(&s.facility, &s.resident_id, &true);

    s.client.set_facility_active(&s.facility, &false);
    assert!(!s.client.get_facility(&s.facility).active);
    assert_contract_err!(s.try_deposit(XLM), Error::FacilityInactive);
    let r = s.client.try_enroll_resident(
        &s.facility,
        &String::from_str(&s.env, "RES-2001"),
        &String::from_str(&s.env, "Another"),
    );
    assert_contract_err!(r, Error::FacilityInactive);

    s.client.set_facility_active(&s.facility, &true);
    s.deposit(XLM);
}

// ----------------------------------------------------------------------
// deposit
// ----------------------------------------------------------------------

#[test]
fn deposit_moves_tokens_into_escrow() {
    let s = Setup::new();
    let amount = 100 * XLM;
    let id = s.deposit(amount);

    assert_eq!(id, FIRST_DEPOSIT_ID);
    assert_eq!(s.client.get_config().next_id, FIRST_DEPOSIT_ID + 1);
    assert_eq!(s.escrow_balance(), amount);
    assert_eq!(s.token.balance(&s.sender), SENDER_FUNDS - amount);

    let d = s.client.get_deposit(&id);
    assert_eq!(d.id, id);
    assert_eq!(d.sender, s.sender);
    assert_eq!(d.facility, s.facility);
    assert_eq!(d.resident_id, s.resident_id);
    assert_eq!(d.amount, amount);
    assert_eq!(d.fee, amount * FEE_BPS as i128 / 10_000);
    assert_eq!(d.memo, s.memo());
    assert_eq!(d.status, DepositStatus::Pending);
    assert_eq!(d.created_ledger, START_LEDGER);
    assert_eq!(d.created_at, START_TIME);
    assert_eq!(d.settled_at, 0);

    assert_eq!(
        s.client
            .get_resident(&s.facility, &s.resident_id)
            .week_total,
        amount
    );
}

#[test]
fn deposit_emits_event() {
    let s = Setup::new();
    let id = s.deposit(10 * XLM);
    let fee = 10 * XLM * FEE_BPS as i128 / 10_000;
    assert_eq!(
        s.last_events(),
        std::vec![(
            (symbol_short!("deposit"), id),
            (10 * XLM, fee, s.facility.clone(), s.resident_id.clone())
        )]
    );
}

#[test]
fn deposit_ids_increment() {
    let s = Setup::new();
    assert_eq!(s.deposit(XLM), 1);
    assert_eq!(s.deposit(XLM), 2);
    assert_eq!(s.deposit(XLM), 3);
}

#[test]
fn unapproved_sender_fails() {
    let s = Setup::new();
    let stranger = Address::generate(&s.env);
    s.token_admin.mint(&stranger, &SENDER_FUNDS);
    let r = s
        .client
        .try_deposit(&stranger, &s.facility, &s.resident_id, &XLM, &s.memo());
    assert_contract_err!(r, Error::NotApproved);

    // A revoked sender is also refused.
    s.client
        .revoke_sender(&s.facility, &s.resident_id, &s.sender);
    assert_contract_err!(s.try_deposit(XLM), Error::NotApproved);
    assert_eq!(s.escrow_balance(), 0);
}

#[test]
fn deposit_amount_bounds() {
    let s = Setup::new();
    assert_contract_err!(s.try_deposit(0), Error::BadAmount);
    assert_contract_err!(s.try_deposit(-XLM), Error::BadAmount);
    assert_contract_err!(s.try_deposit(MAX_DEPOSIT + 1), Error::OverMax);
    // Exactly the max is fine.
    s.deposit(MAX_DEPOSIT);
}

#[test]
fn weekly_cap_enforced_and_resets_after_seven_days() {
    let s = Setup::new();
    s.deposit(MAX_DEPOSIT); // 300
    s.deposit(200 * XLM); // 500 = cap
    assert_contract_err!(s.try_deposit(1), Error::OverWeeklyCap);

    // One second before the window closes: still capped.
    s.advance_seconds(WEEK_SECONDS - 1);
    assert_contract_err!(s.try_deposit(1), Error::OverWeeklyCap);

    // Window rolls over: allowance is back, and the view shows it.
    s.advance_seconds(1);
    let r = s.client.get_resident(&s.facility, &s.resident_id);
    assert_eq!(r.week_total, 0);
    assert_eq!(r.week_start, START_TIME + WEEK_SECONDS);

    s.deposit(MAX_DEPOSIT);
    let r = s.client.get_resident(&s.facility, &s.resident_id);
    assert_eq!(r.week_start, START_TIME + WEEK_SECONDS);
    assert_eq!(r.week_total, MAX_DEPOSIT);
}

#[test]
fn sender_needs_enough_balance() {
    let s = Setup::new();
    let poor = Address::generate(&s.env);
    s.client.approve_sender(&s.facility, &s.resident_id, &poor);
    let r = s
        .client
        .try_deposit(&poor, &s.facility, &s.resident_id, &XLM, &s.memo());
    assert!(r.is_err());
    assert_eq!(s.escrow_balance(), 0);
}

// ----------------------------------------------------------------------
// credit
// ----------------------------------------------------------------------

#[test]
fn credit_pays_settlement_and_fee() {
    let s = Setup::new();
    let amount = 200 * XLM;
    let fee = amount * FEE_BPS as i128 / 10_000; // 1 XLM
    let id = s.deposit(amount);

    s.advance_seconds(60);
    s.client.credit(&s.facility, &id);

    assert_eq!(s.token.balance(&s.settlement), amount - fee);
    assert_eq!(s.token.balance(&s.fee_to), fee);
    assert_eq!(s.escrow_balance(), 0);

    let d = s.client.get_deposit(&id);
    assert_eq!(d.status, DepositStatus::Credited);
    assert_eq!(d.settled_at, START_TIME + 60);

    let r = s.client.get_resident(&s.facility, &s.resident_id);
    assert_eq!(r.total_credited, amount - fee);
    // Credited money still counts toward the weekly cap.
    assert_eq!(r.week_total, amount);
}

#[test]
fn credit_emits_receipt_event() {
    let s = Setup::new();
    let id = s.deposit(100 * XLM);
    s.client.credit(&s.facility, &id);
    let fee = 100 * XLM * FEE_BPS as i128 / 10_000;
    assert_eq!(
        s.last_events(),
        std::vec![(
            (symbol_short!("credit"), id),
            (100 * XLM, fee, s.facility.clone(), s.resident_id.clone())
        )]
    );
}

#[test]
fn credit_with_zero_fee_sends_nothing_to_fee_to() {
    let s = Setup::with_fee(0);
    let id = s.deposit(50 * XLM);
    s.client.credit(&s.facility, &id);
    assert_eq!(s.token.balance(&s.settlement), 50 * XLM);
    assert_eq!(s.token.balance(&s.fee_to), 0);
    assert_eq!(
        s.client
            .get_resident(&s.facility, &s.resident_id)
            .total_credited,
        50 * XLM
    );
}

#[test]
fn total_credited_accumulates() {
    let s = Setup::with_fee(0);
    let a = s.deposit(10 * XLM);
    let b = s.deposit(15 * XLM);
    s.client.credit(&s.facility, &a);
    s.client.credit(&s.facility, &b);
    assert_eq!(
        s.client
            .get_resident(&s.facility, &s.resident_id)
            .total_credited,
        25 * XLM
    );
}

#[test]
fn double_credit_fails_not_pending() {
    let s = Setup::new();
    let id = s.deposit(XLM);
    s.client.credit(&s.facility, &id);
    assert_contract_err!(s.client.try_credit(&s.facility, &id), Error::NotPending);
    let reason = String::from_str(&s.env, "late");
    assert_contract_err!(
        s.client.try_reject(&s.facility, &id, &reason),
        Error::NotPending
    );
    s.advance_ledgers(TIMEOUT_LEDGERS);
    assert_contract_err!(s.client.try_reclaim(&s.sender, &id), Error::NotPending);
}

#[test]
fn wrong_facility_fails() {
    let s = Setup::new();
    let id = s.deposit(XLM);

    let other = Address::generate(&s.env);
    s.client.register_facility(
        &other,
        &String::from_str(&s.env, "Demo State Facility"),
        &Address::generate(&s.env),
        &MAX_DEPOSIT,
        &WEEKLY_CAP,
    );
    assert_contract_err!(s.client.try_credit(&other, &id), Error::WrongFacility);
    let reason = String::from_str(&s.env, "not ours");
    assert_contract_err!(
        s.client.try_reject(&other, &id, &reason),
        Error::WrongFacility
    );

    // The deposit is untouched.
    assert_eq!(s.client.get_deposit(&id).status, DepositStatus::Pending);
    assert_eq!(s.escrow_balance(), XLM);
}

#[test]
fn unknown_deposit_fails() {
    let s = Setup::new();
    assert_contract_err!(s.client.try_get_deposit(&99), Error::NoDeposit);
    assert_contract_err!(s.client.try_credit(&s.facility, &99), Error::NoDeposit);
    assert_contract_err!(s.client.try_reclaim(&s.sender, &99), Error::NoDeposit);
}

// ----------------------------------------------------------------------
// reject
// ----------------------------------------------------------------------

#[test]
fn reject_refunds_sender_and_frees_allowance() {
    let s = Setup::new();
    let amount = 250 * XLM;
    let id = s.deposit(amount);

    s.client.reject(
        &s.facility,
        &id,
        &String::from_str(&s.env, "Sender ID mismatch"),
    );
    // Check events first: any later call (even a view) clears them.
    let fee = amount * FEE_BPS as i128 / 10_000;
    assert_eq!(
        s.last_events(),
        std::vec![(
            (symbol_short!("reject"), id),
            (amount, fee, s.facility.clone(), s.resident_id.clone())
        )]
    );

    assert_eq!(s.token.balance(&s.sender), SENDER_FUNDS);
    assert_eq!(s.escrow_balance(), 0);
    assert_eq!(s.token.balance(&s.settlement), 0);
    assert_eq!(s.token.balance(&s.fee_to), 0);

    let d = s.client.get_deposit(&id);
    assert_eq!(d.status, DepositStatus::Rejected);
    assert_eq!(d.settled_at, START_TIME);

    let r = s.client.get_resident(&s.facility, &s.resident_id);
    assert_eq!(r.week_total, 0);
    assert_eq!(r.total_credited, 0);
}

#[test]
fn reject_event_carries_reason() {
    let s = Setup::new();
    let id = s.deposit(XLM);
    let reason = String::from_str(&s.env, "Resident transferred");
    s.client.reject(&s.facility, &id, &reason);
    let (_, _, data) = s
        .env
        .events()
        .all()
        .iter()
        .find(|(addr, _, _)| *addr == s.contract)
        .unwrap();
    let data = soroban_sdk::Vec::<Val>::try_from_val(&s.env, &data).unwrap();
    let got = String::try_from_val(&s.env, &data.get(4).unwrap()).unwrap();
    assert_eq!(got, reason);
}

#[test]
fn refund_from_previous_window_keeps_current_window_total() {
    let s = Setup::new();
    let old = s.deposit(100 * XLM);

    // New window, new deposit.
    s.advance_seconds(WEEK_SECONDS);
    s.deposit(50 * XLM);

    // Rejecting the old deposit must not eat into this week's total.
    s.client
        .reject(&s.facility, &old, &String::from_str(&s.env, "stale"));
    assert_eq!(
        s.client
            .get_resident(&s.facility, &s.resident_id)
            .week_total,
        50 * XLM
    );
}

// ----------------------------------------------------------------------
// reclaim
// ----------------------------------------------------------------------

#[test]
fn reclaim_before_timeout_fails_then_works_after() {
    let s = Setup::new();
    let amount = 75 * XLM;
    let id = s.deposit(amount);

    assert_contract_err!(s.client.try_reclaim(&s.sender, &id), Error::TooEarly);
    s.advance_ledgers(TIMEOUT_LEDGERS - 1);
    assert_contract_err!(s.client.try_reclaim(&s.sender, &id), Error::TooEarly);

    s.advance_ledgers(1);
    s.client.reclaim(&s.sender, &id);
    assert_eq!(s.last_events()[0].0, (symbol_short!("reclaim"), id));

    assert_eq!(s.token.balance(&s.sender), SENDER_FUNDS);
    assert_eq!(s.escrow_balance(), 0);
    assert_eq!(s.client.get_deposit(&id).status, DepositStatus::Reclaimed);
    assert_eq!(
        s.client
            .get_resident(&s.facility, &s.resident_id)
            .week_total,
        0
    );

    // Once reclaimed the facility can no longer credit it.
    assert_contract_err!(s.client.try_credit(&s.facility, &id), Error::NotPending);
}

#[test]
fn only_original_sender_can_reclaim() {
    let s = Setup::new();
    let id = s.deposit(XLM);
    s.advance_ledgers(TIMEOUT_LEDGERS);
    let thief = Address::generate(&s.env);
    assert_contract_err!(s.client.try_reclaim(&thief, &id), Error::NotApproved);
    assert_eq!(s.escrow_balance(), XLM);
}

// ----------------------------------------------------------------------
// views
// ----------------------------------------------------------------------

#[test]
fn quote_math() {
    let s = Setup::new(); // 50 bps
    assert_eq!(s.client.quote(&(100 * XLM)), (5_000_000, 995_000_000));
    assert_eq!(s.client.quote(&0), (0, 0));
    // Rounds the fee down: 199 * 0.005 = 0.995 -> 0.
    assert_eq!(s.client.quote(&199), (0, 199));
    assert_eq!(s.client.quote(&200), (1, 199));
    assert_contract_err!(s.client.try_quote(&-1), Error::BadAmount);

    // Quote matches what a deposit actually records.
    let id = s.deposit(123 * XLM);
    let (fee, net) = s.client.quote(&(123 * XLM));
    let d = s.client.get_deposit(&id);
    assert_eq!(d.fee, fee);
    assert_eq!(d.amount - d.fee, net);

    let max = Setup::with_fee(MAX_FEE_BPS);
    assert_eq!(max.client.quote(&(100 * XLM)), (XLM, 99 * XLM));
}

#[test]
fn deposit_index_views() {
    let s = Setup::new();
    let sister = Address::generate(&s.env);
    s.token_admin.mint(&sister, &SENDER_FUNDS);
    s.client
        .approve_sender(&s.facility, &s.resident_id, &sister);

    let a = s.deposit(XLM);
    let b = s
        .client
        .deposit(&sister, &s.facility, &s.resident_id, &XLM, &s.memo());
    let c = s.deposit(XLM);

    assert_eq!(
        s.client.resident_deposits(&s.facility, &s.resident_id),
        vec![&s.env, a, b, c]
    );
    assert_eq!(s.client.sender_deposits(&s.sender), vec![&s.env, a, c]);
    assert_eq!(s.client.sender_deposits(&sister), vec![&s.env, b]);

    let nobody = Address::generate(&s.env);
    assert_eq!(s.client.sender_deposits(&nobody).len(), 0);
    assert_eq!(
        s.client
            .resident_deposits(&s.facility, &String::from_str(&s.env, "RES-0000"))
            .len(),
        0
    );
}

// ----------------------------------------------------------------------
// authorization
// ----------------------------------------------------------------------

#[test]
fn deposit_requires_sender_auth() {
    let s = Setup::new();
    let amount = 10 * XLM;
    let id = s.deposit(amount);

    let deposit_args: soroban_sdk::Vec<Val> = (
        s.sender.clone(),
        s.facility.clone(),
        s.resident_id.clone(),
        amount,
        s.memo(),
    )
        .into_val(&s.env);
    let transfer_args: soroban_sdk::Vec<Val> =
        (s.sender.clone(), s.contract.clone(), amount).into_val(&s.env);

    assert_eq!(
        s.env.auths(),
        std::vec![(
            s.sender.clone(),
            AuthorizedInvocation {
                function: AuthorizedFunction::Contract((
                    s.contract.clone(),
                    Symbol::new(&s.env, "deposit"),
                    deposit_args,
                )),
                sub_invocations: std::vec![AuthorizedInvocation {
                    function: AuthorizedFunction::Contract((
                        s.token.address.clone(),
                        Symbol::new(&s.env, "transfer"),
                        transfer_args,
                    )),
                    sub_invocations: std::vec![],
                }],
            }
        )]
    );
    assert_eq!(id, FIRST_DEPOSIT_ID);
}

#[test]
fn credit_requires_facility_auth() {
    let s = Setup::new();
    let id = s.deposit(XLM);
    s.client.credit(&s.facility, &id);
    assert_eq!(
        s.env.auths(),
        std::vec![(
            s.facility.clone(),
            AuthorizedInvocation {
                function: AuthorizedFunction::Contract((
                    s.contract.clone(),
                    symbol_short!("credit"),
                    (s.facility.clone(), id).into_val(&s.env),
                )),
                sub_invocations: std::vec![],
            }
        )]
    );
}

#[test]
fn admin_functions_require_admin_auth() {
    let s = Setup::new();
    let f = Address::generate(&s.env);
    let name = String::from_str(&s.env, "Demo Annex");
    s.client
        .register_facility(&f, &name, &s.settlement, &MAX_DEPOSIT, &WEEKLY_CAP);
    let (who, _) = s.env.auths().into_iter().next().unwrap();
    assert_eq!(who, s.admin);

    s.client.set_facility_active(&f, &false);
    let (who, _) = s.env.auths().into_iter().next().unwrap();
    assert_eq!(who, s.admin);
}

#[test]
fn facility_functions_require_facility_auth() {
    let s = Setup::new();
    let cousin = Address::generate(&s.env);

    s.client
        .approve_sender(&s.facility, &s.resident_id, &cousin);
    assert_eq!(s.env.auths()[0].0, s.facility);

    s.client.revoke_sender(&s.facility, &s.resident_id, &cousin);
    assert_eq!(s.env.auths()[0].0, s.facility);

    let id = s.deposit(XLM);
    s.client
        .reject(&s.facility, &id, &String::from_str(&s.env, "no"));
    assert_eq!(s.env.auths()[0].0, s.facility);
}

#[test]
fn reclaim_requires_sender_auth() {
    let s = Setup::new();
    let id = s.deposit(XLM);
    s.advance_ledgers(TIMEOUT_LEDGERS);
    s.client.reclaim(&s.sender, &id);
    assert_eq!(
        s.env.auths(),
        std::vec![(
            s.sender.clone(),
            AuthorizedInvocation {
                function: AuthorizedFunction::Contract((
                    s.contract.clone(),
                    symbol_short!("reclaim"),
                    (s.sender.clone(), id).into_val(&s.env),
                )),
                sub_invocations: std::vec![],
            }
        )]
    );
}

#[test]
fn calls_without_auth_are_refused() {
    let s = Setup::new();
    let id = s.deposit(XLM);

    // Switch from "mock everything" to "no signatures at all".
    s.env.set_auths(&[]);

    assert!(s.client.try_credit(&s.facility, &id).is_err());
    assert!(s
        .client
        .try_reject(&s.facility, &id, &String::from_str(&s.env, "x"))
        .is_err());
    assert!(s.try_deposit(XLM).is_err());
    assert!(s
        .client
        .try_approve_sender(&s.facility, &s.resident_id, &Address::generate(&s.env))
        .is_err());
    assert!(s
        .client
        .try_register_facility(
            &Address::generate(&s.env),
            &String::from_str(&s.env, "Demo Annex"),
            &s.settlement,
            &MAX_DEPOSIT,
            &WEEKLY_CAP,
        )
        .is_err());

    // Nothing moved.
    assert_eq!(s.client.get_deposit(&id).status, DepositStatus::Pending);
    assert_eq!(s.escrow_balance(), XLM);
}
