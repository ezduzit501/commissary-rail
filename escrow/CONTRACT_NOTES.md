# Commissary Rail contract (draft README section)

Soroban escrow on Stellar testnet. A family member sends tokens (native XLM via its Stellar Asset
Contract) to a resident of a correctional facility. Funds sit in the contract until the facility
credits them to the resident's commissary or rejects them. If the facility does nothing before a
timeout, the sender takes the money back. All names in the demo are fake ("Demo County Facility",
resident "RES-1042").

Source: `contracts/commissary_rail/src/` (`lib.rs` entry points, `types.rs` storage types,
`error.rs` error codes, `events.rs` events, `storage.rs` storage + TTL helpers, `test.rs` tests).

Build: `cargo build --target wasm32v1-none --release` ->
`target/wasm32v1-none/release/commissary_rail.wasm`. Test: `cargo test`.

## Roles
- **Admin**: set at `init`. Registers and pauses facilities.
- **Facility operator**: the facility's address is its key. Enrolls residents, approves senders,
  credits or rejects deposits.
- **Sender**: an approved family member. Deposits and, after the timeout, reclaims.

## Functions

| Function | Auth | What it does |
|---|---|---|
| `init(admin, token, fee_bps, fee_to, timeout_ledgers)` | admin | One-time setup. `fee_bps` 0..=100 (max 1%). Errors: `AlreadyInit`, `BadFee`. |
| `register_facility(facility, name, settlement, max_deposit, weekly_cap)` | admin | Adds an active facility. Net credits go to `settlement`. Errors: `Exists`, `BadAmount`. |
| `set_facility_active(facility, active)` | admin | Pauses or resumes a facility (blocks new deposits/enrollments). |
| `enroll_resident(facility, resident_id, display)` | facility | Adds a resident. Errors: `NoFacility`, `FacilityInactive`, `Exists`. |
| `set_resident_active(facility, resident_id, active)` | facility | Turns a resident on or off. |
| `approve_sender(facility, resident_id, sender)` | facility | Puts `sender` on the resident's approved list. |
| `revoke_sender(facility, resident_id, sender)` | facility | Takes `sender` off the list. Pending deposits stay as they are. |
| `deposit(sender, facility, resident_id, amount, memo) -> u64` | sender | Moves `amount` into escrow, status `Pending`. Checks: facility active, resident active, sender approved, `0 < amount <= max_deposit`, 7-day total `<= weekly_cap`. Returns the deposit id. |
| `credit(facility, deposit_id)` | facility | Pays `amount - fee` to settlement and `fee` to `fee_to`. Adds the net to `total_credited`. Status `Credited`. Its event is the receipt. |
| `reject(facility, deposit_id, reason)` | facility | Refunds the full amount to the sender, gives back weekly allowance. Status `Rejected`. |
| `reclaim(sender, deposit_id)` | sender | After `timeout_ledgers` ledgers with no action, refunds the full amount. Status `Reclaimed`. Error before then: `TooEarly`. |
| `get_config() -> Config` | none | Global settings, including `next_id`. |
| `get_facility(facility) -> Facility` | none | Facility record. |
| `get_resident(facility, resident_id) -> Resident` | none | Resident record; `week_total` reflects the current 7-day window. |
| `get_deposit(id) -> Deposit` | none | One deposit. |
| `resident_deposits(facility, resident_id) -> Vec<u64>` | none | Every deposit id for a resident, oldest first. |
| `sender_deposits(sender) -> Vec<u64>` | none | Every deposit id from a sender, oldest first. |
| `is_approved(facility, resident_id, sender) -> bool` | none | Whether the sender is on the list. |
| `quote(amount) -> (i128, i128)` | none | `(fee, net)` for an amount, fee rounded down. |

## Deposit lifecycle

```
deposit ──> Pending ──credit──> Credited
               │──reject───> Rejected   (full refund)
               └──reclaim──> Reclaimed  (full refund, after timeout)
```

## Events
Topics `(name, deposit_id)`; data `(amount, fee, facility, resident_id)`.
Names: `deposit`, `credit`, `reject`, `reclaim`. `reject` adds `reason` as a 5th data item.

## Errors
`AlreadyInit=1, NotInit=2, BadFee=3, NoFacility=4, FacilityInactive=5, NoResident=6,
NotApproved=7, BadAmount=8, OverMax=9, OverWeeklyCap=10, NoDeposit=11, NotPending=12,
WrongFacility=13, TooEarly=14, Exists=15`. A failed simulation shows `Error(Contract, #N)`.

## Amounts
i128 stroops, 7 decimals (1 XLM = 10,000,000). Fee = `amount * fee_bps / 10000`.

## Tests
38 unit tests in `src/test.rs`: init and fee bounds, facility/resident setup, sender approval,
deposit escrow and limits, weekly cap and its reset, credit payouts and fees, reject and reclaim
refunds, timeout, wrong facility, double settlement, quote math, views, events, and auth checks
(`env.auths()` and calls with no signatures).
