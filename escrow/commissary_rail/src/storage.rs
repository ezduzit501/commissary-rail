//! Typed storage helpers. Every write also extends the entry's TTL so demo
//! data does not get archived (about 30 days at ~5s per ledger).

use soroban_sdk::{panic_with_error, Address, Env, String, Vec};

use crate::error::Error;
use crate::types::{Config, DataKey, Deposit, Facility, Resident};

const DAY_IN_LEDGERS: u32 = 17_280;
/// Extend entries to ~30 days of ledgers...
pub const BUMP_AMOUNT: u32 = 30 * DAY_IN_LEDGERS;
/// ...whenever fewer than ~29 days remain.
pub const BUMP_THRESHOLD: u32 = BUMP_AMOUNT - DAY_IN_LEDGERS;

// ---------- instance ----------

pub fn has_config(env: &Env) -> bool {
    env.storage().instance().has(&DataKey::Config)
}

pub fn get_config(env: &Env) -> Config {
    env.storage()
        .instance()
        .get(&DataKey::Config)
        .unwrap_or_else(|| panic_with_error!(env, Error::NotInit))
}

pub fn set_config(env: &Env, config: &Config) {
    env.storage().instance().set(&DataKey::Config, config);
    bump_instance(env);
}

pub fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(BUMP_THRESHOLD, BUMP_AMOUNT);
}

// ---------- persistent ----------

fn set_persistent<V>(env: &Env, key: &DataKey, value: &V)
where
    V: soroban_sdk::IntoVal<Env, soroban_sdk::Val>,
{
    let store = env.storage().persistent();
    store.set(key, value);
    store.extend_ttl(key, BUMP_THRESHOLD, BUMP_AMOUNT);
}

/// Extend a persistent entry that was read but not rewritten (e.g. a facility
/// that keeps taking deposits) so it stays live while in use.
fn touch(env: &Env, key: &DataKey) {
    env.storage()
        .persistent()
        .extend_ttl(key, BUMP_THRESHOLD, BUMP_AMOUNT);
}

pub fn has_facility(env: &Env, facility: &Address) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::Facility(facility.clone()))
}

pub fn get_facility(env: &Env, facility: &Address) -> Facility {
    env.storage()
        .persistent()
        .get(&DataKey::Facility(facility.clone()))
        .unwrap_or_else(|| panic_with_error!(env, Error::NoFacility))
}

pub fn set_facility(env: &Env, facility: &Address, value: &Facility) {
    set_persistent(env, &DataKey::Facility(facility.clone()), value);
}

pub fn touch_facility(env: &Env, facility: &Address) {
    touch(env, &DataKey::Facility(facility.clone()));
}

pub fn has_resident(env: &Env, facility: &Address, resident_id: &String) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::Resident(facility.clone(), resident_id.clone()))
}

pub fn get_resident(env: &Env, facility: &Address, resident_id: &String) -> Resident {
    env.storage()
        .persistent()
        .get(&DataKey::Resident(facility.clone(), resident_id.clone()))
        .unwrap_or_else(|| panic_with_error!(env, Error::NoResident))
}

pub fn set_resident(env: &Env, value: &Resident) {
    let key = DataKey::Resident(value.facility.clone(), value.resident_id.clone());
    set_persistent(env, &key, value);
}

pub fn get_deposit(env: &Env, id: u64) -> Deposit {
    env.storage()
        .persistent()
        .get(&DataKey::Deposit(id))
        .unwrap_or_else(|| panic_with_error!(env, Error::NoDeposit))
}

pub fn set_deposit(env: &Env, value: &Deposit) {
    set_persistent(env, &DataKey::Deposit(value.id), value);
}

pub fn is_approved(env: &Env, facility: &Address, resident_id: &String, sender: &Address) -> bool {
    env.storage()
        .persistent()
        .get(&approved_key(facility, resident_id, sender))
        .unwrap_or(false)
}

pub fn set_approved(env: &Env, facility: &Address, resident_id: &String, sender: &Address) {
    set_persistent(env, &approved_key(facility, resident_id, sender), &true);
}

pub fn remove_approved(env: &Env, facility: &Address, resident_id: &String, sender: &Address) {
    env.storage()
        .persistent()
        .remove(&approved_key(facility, resident_id, sender));
}

fn approved_key(facility: &Address, resident_id: &String, sender: &Address) -> DataKey {
    DataKey::Approved(facility.clone(), resident_id.clone(), sender.clone())
}

// ---------- deposit indexes ----------

fn read_ids(env: &Env, key: &DataKey) -> Vec<u64> {
    env.storage()
        .persistent()
        .get(key)
        .unwrap_or_else(|| Vec::new(env))
}

fn push_id(env: &Env, key: DataKey, id: u64) {
    let mut ids = read_ids(env, &key);
    ids.push_back(id);
    set_persistent(env, &key, &ids);
}

pub fn resident_deposits(env: &Env, facility: &Address, resident_id: &String) -> Vec<u64> {
    read_ids(
        env,
        &DataKey::ResidentDeposits(facility.clone(), resident_id.clone()),
    )
}

pub fn sender_deposits(env: &Env, sender: &Address) -> Vec<u64> {
    read_ids(env, &DataKey::SenderDeposits(sender.clone()))
}

/// Record a new deposit id in both the resident and sender indexes.
pub fn index_deposit(env: &Env, d: &Deposit) {
    push_id(
        env,
        DataKey::ResidentDeposits(d.facility.clone(), d.resident_id.clone()),
        d.id,
    );
    push_id(env, DataKey::SenderDeposits(d.sender.clone()), d.id);
}
