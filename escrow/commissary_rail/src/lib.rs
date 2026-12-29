//! # Commissary Rail
//!
//! A Soroban escrow that lets families send money to a person inside a
//! correctional facility.
//!
//! 1. The admin registers a facility (keyed by its operator address).
//! 2. The facility enrolls residents and approves who may send to them.
//! 3. An approved sender `deposit`s tokens into escrow (status `Pending`).
//! 4. The facility either `credit`s the deposit (net to its settlement
//!    account, protocol fee to `fee_to`) or `reject`s it (full refund).
//! 5. If the facility does nothing for `timeout_ledgers`, the sender may
//!    `reclaim` the full amount.
//!
//! Limits: a per-deposit maximum and a per-resident cap over a 7-day window.
//! Errors are raised with `panic_with_error!` so function return types stay
//! exactly as listed in SPEC.md (the front end's generated client relies on
//! them); failed calls surface as `Error(Contract, #code)`.

#![no_std]

mod error;
mod events;
mod storage;
mod types;

#[cfg(test)]
mod test;

pub use error::Error;
pub use types::{Config, DataKey, Deposit, DepositStatus, Facility, Resident};

use soroban_sdk::{contract, contractimpl, panic_with_error, token, Address, Env, String, Vec};

/// Highest protocol fee the contract accepts: 100 bps = 1%.
pub const MAX_FEE_BPS: u32 = 100;
/// Basis-point denominator.
pub const BPS_DENOMINATOR: i128 = 10_000;
/// Length of a weekly-cap window in seconds of ledger time.
pub const WEEK_SECONDS: u64 = 604_800;
/// First deposit id handed out (0 is never a valid id).
pub const FIRST_DEPOSIT_ID: u64 = 1;

#[contract]
pub struct CommissaryRail;

#[contractimpl]
impl CommissaryRail {
    // ------------------------------------------------------------------
    // Setup
    // ------------------------------------------------------------------

    /// One-time setup. `fee_bps` must be <= 100.
    pub fn init(
        env: Env,
        admin: Address,
        token: Address,
        fee_bps: u32,
        fee_to: Address,
        timeout_ledgers: u32,
    ) {
        if storage::has_config(&env) {
            panic_with_error!(&env, Error::AlreadyInit);
        }
        admin.require_auth();
        if fee_bps > MAX_FEE_BPS {
            panic_with_error!(&env, Error::BadFee);
        }
        storage::set_config(
            &env,
            &Config {
                admin,
                token,
                fee_bps,
                fee_to,
                timeout_ledgers,
                next_id: FIRST_DEPOSIT_ID,
            },
        );
    }

    /// Admin registers a facility. `facility` is the operator address and the key.
    pub fn register_facility(
        env: Env,
        facility: Address,
        name: String,
        settlement: Address,
        max_deposit: i128,
        weekly_cap: i128,
    ) {
        let config = storage::get_config(&env);
        config.admin.require_auth();
        if storage::has_facility(&env, &facility) {
            panic_with_error!(&env, Error::Exists);
        }
        if max_deposit <= 0 || weekly_cap <= 0 {
            panic_with_error!(&env, Error::BadAmount);
        }
        storage::set_facility(
            &env,
            &facility,
            &Facility {
                name,
                operator: facility.clone(),
                settlement,
                max_deposit,
                weekly_cap,
                active: true,
            },
        );
        storage::bump_instance(&env);
    }

    /// Admin pauses or resumes a facility. A paused facility takes no new
    /// deposits or enrollments; pending deposits can still be settled or reclaimed.
    pub fn set_facility_active(env: Env, facility: Address, active: bool) {
        let config = storage::get_config(&env);
        config.admin.require_auth();
        let mut record = storage::get_facility(&env, &facility);
        record.active = active;
        storage::set_facility(&env, &facility, &record);
        storage::bump_instance(&env);
    }

    // ------------------------------------------------------------------
    // Facility operations
    // ------------------------------------------------------------------

    /// Facility enrolls a resident so they can receive deposits.
    pub fn enroll_resident(env: Env, facility: Address, resident_id: String, display: String) {
        facility.require_auth();
        let record = storage::get_facility(&env, &facility);
        if !record.active {
            panic_with_error!(&env, Error::FacilityInactive);
        }
        if storage::has_resident(&env, &facility, &resident_id) {
            panic_with_error!(&env, Error::Exists);
        }
        storage::set_resident(
            &env,
            &Resident {
                facility,
                resident_id,
                display,
                total_credited: 0,
                week_start: env.ledger().timestamp(),
                week_total: 0,
                active: true,
            },
        );
        storage::bump_instance(&env);
    }

    /// Facility turns a resident on or off (e.g. on release or transfer).
    pub fn set_resident_active(env: Env, facility: Address, resident_id: String, active: bool) {
        facility.require_auth();
        let mut resident = storage::get_resident(&env, &facility, &resident_id);
        resident.active = active;
        storage::set_resident(&env, &resident);
        storage::bump_instance(&env);
    }

    /// Facility adds `sender` to a resident's approved sender list.
    pub fn approve_sender(env: Env, facility: Address, resident_id: String, sender: Address) {
        facility.require_auth();
        // Only enrolled residents can have senders.
        storage::get_resident(&env, &facility, &resident_id);
        storage::set_approved(&env, &facility, &resident_id, &sender);
        storage::bump_instance(&env);
    }

    /// Facility removes `sender` from a resident's approved sender list.
    /// Deposits already in escrow are unaffected.
    pub fn revoke_sender(env: Env, facility: Address, resident_id: String, sender: Address) {
        facility.require_auth();
        storage::remove_approved(&env, &facility, &resident_id, &sender);
        storage::bump_instance(&env);
    }

    // ------------------------------------------------------------------
    // Deposit lifecycle
    // ------------------------------------------------------------------

    /// Approved sender moves `amount` (fee included) into escrow.
    /// Returns the new deposit id.
    pub fn deposit(
        env: Env,
        sender: Address,
        facility: Address,
        resident_id: String,
        amount: i128,
        memo: String,
    ) -> u64 {
        sender.require_auth();
        let mut config = storage::get_config(&env);

        let record = storage::get_facility(&env, &facility);
        if !record.active {
            panic_with_error!(&env, Error::FacilityInactive);
        }
        let mut resident = storage::get_resident(&env, &facility, &resident_id);
        if !resident.active {
            panic_with_error!(&env, Error::NoResident);
        }
        if !storage::is_approved(&env, &facility, &resident_id, &sender) {
            panic_with_error!(&env, Error::NotApproved);
        }
        if amount <= 0 {
            panic_with_error!(&env, Error::BadAmount);
        }
        if amount > record.max_deposit {
            panic_with_error!(&env, Error::OverMax);
        }

        let now = env.ledger().timestamp();
        roll_week(&mut resident, now);
        if resident.week_total + amount > record.weekly_cap {
            panic_with_error!(&env, Error::OverWeeklyCap);
        }
        resident.week_total += amount;

        let id = config.next_id;
        config.next_id += 1;
        let deposit = Deposit {
            id,
            sender: sender.clone(),
            facility: facility.clone(),
            resident_id,
            amount,
            fee: fee_for(amount, config.fee_bps),
            memo,
            status: DepositStatus::Pending,
            created_ledger: env.ledger().sequence(),
            created_at: now,
            settled_at: 0,
        };

        // Effects first, then the token interaction.
        storage::set_config(&env, &config);
        storage::set_resident(&env, &resident);
        storage::set_deposit(&env, &deposit);
        storage::index_deposit(&env, &deposit);
        storage::touch_facility(&env, &facility);

        token::TokenClient::new(&env, &config.token).transfer(
            &sender,
            env.current_contract_address(),
            &amount,
        );

        events::deposited(&env, &deposit);
        id
    }

    /// Facility credits a pending deposit to the resident's commissary.
    /// Pays `amount - fee` to the facility's settlement account and `fee` to `fee_to`.
    pub fn credit(env: Env, facility: Address, deposit_id: u64) {
        facility.require_auth();
        let config = storage::get_config(&env);
        let mut deposit = load_pending_for_facility(&env, &facility, deposit_id);
        let record = storage::get_facility(&env, &facility);
        let mut resident = storage::get_resident(&env, &facility, &deposit.resident_id);

        let net = deposit.amount - deposit.fee;
        resident.total_credited += net;
        deposit.status = DepositStatus::Credited;
        deposit.settled_at = env.ledger().timestamp();
        storage::set_resident(&env, &resident);
        storage::set_deposit(&env, &deposit);
        storage::bump_instance(&env);

        let token = token::TokenClient::new(&env, &config.token);
        let escrow = env.current_contract_address();
        if net > 0 {
            token.transfer(&escrow, &record.settlement, &net);
        }
        if deposit.fee > 0 {
            token.transfer(&escrow, &config.fee_to, &deposit.fee);
        }

        events::credited(&env, &deposit);
    }

    /// Facility rejects a pending deposit; the sender gets the full amount back.
    pub fn reject(env: Env, facility: Address, deposit_id: u64, reason: String) {
        facility.require_auth();
        let deposit = load_pending_for_facility(&env, &facility, deposit_id);
        let deposit = refund(&env, deposit, DepositStatus::Rejected);
        events::rejected(&env, &deposit, reason);
    }

    /// Sender takes back a deposit the facility never settled, once
    /// `timeout_ledgers` have passed since it was made.
    pub fn reclaim(env: Env, sender: Address, deposit_id: u64) {
        sender.require_auth();
        let config = storage::get_config(&env);
        let deposit = storage::get_deposit(&env, deposit_id);
        if deposit.sender != sender {
            panic_with_error!(&env, Error::NotApproved);
        }
        if deposit.status != DepositStatus::Pending {
            panic_with_error!(&env, Error::NotPending);
        }
        let unlock_at = deposit
            .created_ledger
            .saturating_add(config.timeout_ledgers);
        if env.ledger().sequence() < unlock_at {
            panic_with_error!(&env, Error::TooEarly);
        }
        let deposit = refund(&env, deposit, DepositStatus::Reclaimed);
        events::reclaimed(&env, &deposit);
    }

    // ------------------------------------------------------------------
    // Views
    // ------------------------------------------------------------------

    pub fn get_config(env: Env) -> Config {
        storage::get_config(&env)
    }

    pub fn get_facility(env: Env, facility: Address) -> Facility {
        storage::get_facility(&env, &facility)
    }

    /// Resident record. If the stored 7-day window has expired, the result
    /// shows the fresh window a new deposit would open (week_total = 0),
    /// so `weekly_cap - week_total` is always the true remaining allowance.
    pub fn get_resident(env: Env, facility: Address, resident_id: String) -> Resident {
        let mut resident = storage::get_resident(&env, &facility, &resident_id);
        roll_week(&mut resident, env.ledger().timestamp());
        resident
    }

    pub fn get_deposit(env: Env, id: u64) -> Deposit {
        storage::get_deposit(&env, id)
    }

    /// All deposit ids ever made to a resident, oldest first.
    pub fn resident_deposits(env: Env, facility: Address, resident_id: String) -> Vec<u64> {
        storage::resident_deposits(&env, &facility, &resident_id)
    }

    /// All deposit ids a sender has made, oldest first.
    pub fn sender_deposits(env: Env, sender: Address) -> Vec<u64> {
        storage::sender_deposits(&env, &sender)
    }

    pub fn is_approved(env: Env, facility: Address, resident_id: String, sender: Address) -> bool {
        storage::is_approved(&env, &facility, &resident_id, &sender)
    }

    /// `(fee, net)` the resident's facility would receive for a deposit of `amount`.
    pub fn quote(env: Env, amount: i128) -> (i128, i128) {
        if amount < 0 {
            panic_with_error!(&env, Error::BadAmount);
        }
        let fee = fee_for(amount, storage::get_config(&env).fee_bps);
        (fee, amount - fee)
    }
}

// ----------------------------------------------------------------------
// Internal helpers
// ----------------------------------------------------------------------

/// Protocol fee for `amount`, rounded down.
fn fee_for(amount: i128, fee_bps: u32) -> i128 {
    amount * fee_bps as i128 / BPS_DENOMINATOR
}

/// Open a new 7-day window if the current one has run out.
fn roll_week(resident: &mut Resident, now: u64) {
    if now >= resident.week_start.saturating_add(WEEK_SECONDS) {
        resident.week_start = now;
        resident.week_total = 0;
    }
}

/// Load a deposit that `facility` is allowed to settle right now.
fn load_pending_for_facility(env: &Env, facility: &Address, deposit_id: u64) -> Deposit {
    let deposit = storage::get_deposit(env, deposit_id);
    if deposit.facility != *facility {
        panic_with_error!(env, Error::WrongFacility);
    }
    if deposit.status != DepositStatus::Pending {
        panic_with_error!(env, Error::NotPending);
    }
    deposit
}

/// Return the full escrowed amount to the sender, free up the resident's
/// weekly allowance, and mark the deposit final with `status`.
fn refund(env: &Env, mut deposit: Deposit, status: DepositStatus) -> Deposit {
    let config = storage::get_config(env);

    // Only give allowance back if the deposit counted toward the current window.
    let mut resident = storage::get_resident(env, &deposit.facility, &deposit.resident_id);
    if deposit.created_at >= resident.week_start {
        resident.week_total = (resident.week_total - deposit.amount).max(0);
        storage::set_resident(env, &resident);
    }

    deposit.status = status;
    deposit.settled_at = env.ledger().timestamp();
    storage::set_deposit(env, &deposit);
    storage::bump_instance(env);

    token::TokenClient::new(env, &config.token).transfer(
        &env.current_contract_address(),
        &deposit.sender,
        &deposit.amount,
    );
    deposit
}
