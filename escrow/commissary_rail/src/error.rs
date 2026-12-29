//! Contract error codes.
//!
//! The numeric values are part of the public API: the front end maps
//! `Error(Contract, #N)` from a failed simulation back to these names.

use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    /// `init` was already called.
    AlreadyInit = 1,
    /// The contract has not been initialized yet.
    NotInit = 2,
    /// `fee_bps` is above the protocol maximum (100 bps = 1%).
    BadFee = 3,
    /// No facility is registered under the given operator address.
    NoFacility = 4,
    /// The facility exists but is not accepting deposits.
    FacilityInactive = 5,
    /// The resident is not enrolled (or is inactive) at this facility.
    NoResident = 6,
    /// The sender is not on the resident's approved sender list,
    /// or is not the original sender of a deposit.
    NotApproved = 7,
    /// Amount must be strictly positive (or a limit was set to <= 0).
    BadAmount = 8,
    /// Amount is above the facility's per-deposit maximum.
    OverMax = 9,
    /// Deposit would exceed the resident's 7-day cap.
    OverWeeklyCap = 10,
    /// No deposit with that id.
    NoDeposit = 11,
    /// The deposit was already credited, rejected or reclaimed.
    NotPending = 12,
    /// The deposit belongs to a different facility.
    WrongFacility = 13,
    /// The reclaim timeout has not elapsed yet.
    TooEarly = 14,
    /// The facility or resident already exists.
    Exists = 15,
}
