//! Storage types. Field names and order are part of the public API
//! (they surface in the contract spec the front end generates its client from).

use soroban_sdk::{contracttype, Address, String};

/// Global settings, kept in instance storage.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Config {
    /// May register facilities and toggle them on and off.
    pub admin: Address,
    /// SEP-41 token used for every deposit (native XLM SAC on testnet).
    pub token: Address,
    /// Protocol fee in basis points, 0..=100.
    pub fee_bps: u32,
    /// Receives the protocol fee when a deposit is credited.
    pub fee_to: Address,
    /// Ledgers a deposit must stay pending before its sender may reclaim it.
    pub timeout_ledgers: u32,
    /// Id the next deposit will receive.
    pub next_id: u64,
}

/// A correctional facility. Keyed by its operator address.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Facility {
    pub name: String,
    /// The operator account: signs enroll / approve / credit / reject.
    pub operator: Address,
    /// Where credited funds (net of fee) are paid.
    pub settlement: Address,
    /// Per-deposit ceiling, in stroops.
    pub max_deposit: i128,
    /// Ceiling per resident per 7-day window, in stroops.
    pub weekly_cap: i128,
    pub active: bool,
}

/// A person whose commissary account can receive deposits.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Resident {
    pub facility: Address,
    /// Facility-issued id, e.g. "RES-1042".
    pub resident_id: String,
    /// Display label shown to approved senders.
    pub display: String,
    /// Lifetime net amount credited to the commissary.
    pub total_credited: i128,
    /// Ledger timestamp (seconds) the current 7-day window opened.
    pub week_start: u64,
    /// Amount deposited (pending or credited) in the current window.
    pub week_total: i128,
    pub active: bool,
}

/// Lifecycle of a deposit. Only `Pending` can move; the rest are final.
#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum DepositStatus {
    Pending,
    Credited,
    Rejected,
    Reclaimed,
}

/// One escrowed transfer from a sender to a resident.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Deposit {
    pub id: u64,
    pub sender: Address,
    pub facility: Address,
    pub resident_id: String,
    /// Gross amount held in escrow (fee included).
    pub amount: i128,
    /// Fee taken from `amount` if credited (fixed at deposit time).
    pub fee: i128,
    pub memo: String,
    pub status: DepositStatus,
    /// Ledger sequence at deposit; drives the reclaim timeout.
    pub created_ledger: u32,
    /// Ledger timestamp at deposit.
    pub created_at: u64,
    /// Ledger timestamp of credit / reject / reclaim; 0 while pending.
    pub settled_at: u64,
}

/// Storage keys. `Config` lives in instance storage; everything else is persistent.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    Config,
    /// operator -> Facility
    Facility(Address),
    /// (facility, resident_id) -> Resident
    Resident(Address, String),
    /// id -> Deposit
    Deposit(u64),
    /// (facility, resident_id) -> Vec<u64> of deposit ids
    ResidentDeposits(Address, String),
    /// sender -> Vec<u64> of deposit ids
    SenderDeposits(Address),
    /// (facility, resident_id, sender) -> bool
    Approved(Address, String, Address),
}
