//! Events. Every event has topics `(name, deposit_id)` and data
//! `(amount, fee, facility, resident_id)`, matching SPEC.md.
//! The `credit` event is the on-chain receipt for a completed deposit.

use soroban_sdk::{contractevent, Address, Env, String};

use crate::types::Deposit;

/// Emitted when funds enter escrow.
#[contractevent(topics = ["deposit"], data_format = "vec")]
pub struct DepositEvent {
    #[topic]
    pub id: u64,
    pub amount: i128,
    pub fee: i128,
    pub facility: Address,
    pub resident_id: String,
}

/// Emitted when the facility credits a deposit (the receipt).
#[contractevent(topics = ["credit"], data_format = "vec")]
pub struct CreditEvent {
    #[topic]
    pub id: u64,
    pub amount: i128,
    pub fee: i128,
    pub facility: Address,
    pub resident_id: String,
}

/// Emitted when the facility rejects a deposit and the sender is refunded.
/// `reason` is appended after the four standard data fields.
#[contractevent(topics = ["reject"], data_format = "vec")]
pub struct RejectEvent {
    #[topic]
    pub id: u64,
    pub amount: i128,
    pub fee: i128,
    pub facility: Address,
    pub resident_id: String,
    pub reason: String,
}

/// Emitted when the sender reclaims a deposit after the timeout.
#[contractevent(topics = ["reclaim"], data_format = "vec")]
pub struct ReclaimEvent {
    #[topic]
    pub id: u64,
    pub amount: i128,
    pub fee: i128,
    pub facility: Address,
    pub resident_id: String,
}

pub fn deposited(env: &Env, d: &Deposit) {
    DepositEvent {
        id: d.id,
        amount: d.amount,
        fee: d.fee,
        facility: d.facility.clone(),
        resident_id: d.resident_id.clone(),
    }
    .publish(env);
}

pub fn credited(env: &Env, d: &Deposit) {
    CreditEvent {
        id: d.id,
        amount: d.amount,
        fee: d.fee,
        facility: d.facility.clone(),
        resident_id: d.resident_id.clone(),
    }
    .publish(env);
}

pub fn rejected(env: &Env, d: &Deposit, reason: String) {
    RejectEvent {
        id: d.id,
        amount: d.amount,
        fee: d.fee,
        facility: d.facility.clone(),
        resident_id: d.resident_id.clone(),
        reason,
    }
    .publish(env);
}

pub fn reclaimed(env: &Env, d: &Deposit) {
    ReclaimEvent {
        id: d.id,
        amount: d.amount,
        fee: d.fee,
        facility: d.facility.clone(),
        resident_id: d.resident_id.clone(),
    }
    .publish(env);
}
