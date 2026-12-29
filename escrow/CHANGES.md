# Contract changes vs SPEC.md

Nothing in the spec was impossible. Every function, argument name, type, error code and storage
type is implemented as written. The items below are additions or choices where the spec was silent.

## SDK version
- soroban-sdk **23.5.3** (spec says 23.x). Newer 30.x exists; stayed on 23 as the spec asks.
- `Cargo.lock` pins `ed25519-dalek` to 2.2.0. Without that, cargo resolves 3.0.0 for
  `soroban-env-host` 23.0.1 and the test build fails. Wasm build is not affected.

## Additions (do not change existing API)
1. `set_facility_active(facility: Address, active: bool)`: admin auth. Without it nothing could make
   `Facility.active` false, so `FacilityInactive` (5) could never fire. Paused facility: no new
   deposits or enrollments; pending deposits can still be credited, rejected or reclaimed.
2. `set_resident_active(facility: Address, resident_id: String, active: bool)`: facility auth.
   Same reason for `Resident.active`. Depositing to an inactive resident fails with `NoResident` (6),
   since the spec has no `ResidentInactive` code.
3. `reject` event data has a 5th element, `reason: String`, after the standard
   `(amount, fee, facility, resident_id)`. The spec takes a reason but stores it nowhere, so it
   would be lost. Positional parsing of items 0..3 still works.

## Choices where the spec was silent
- Errors are raised with `panic_with_error!` instead of returning `Result`, so return types are
  exactly the spec's (`deposit -> u64`, `get_facility -> Facility`, ...). The JS client then gets
  plain values; failures come back as `Error(Contract, #N)`.
- Deposit ids start at **1** (`Config.next_id = 1` after `init`). 0 is never a valid id.
- `reclaim` by someone who is not the deposit's sender fails with `NotApproved` (7).
- `credit` / `reject` check `WrongFacility` (13) before `NotPending` (12).
- `register_facility` with `max_deposit <= 0` or `weekly_cap <= 0` fails with `BadAmount` (8);
  registering the same facility twice fails with `Exists` (15). Enrolling the same resident twice
  also fails with `Exists`.
- `approve_sender` requires the resident to be enrolled (`NoResident`). `revoke_sender` of a sender
  who was never approved is a no-op.
- Weekly window: opens at enrollment (`week_start = now`). When a deposit arrives at or after
  `week_start + 604800`, a new window opens at that moment with `week_total = 0`.
  `get_resident` applies the same roll-over to what it returns, so `weekly_cap - week_total` is
  always the real remaining allowance.
- `reject` / `reclaim` subtract from `week_total` only if the deposit was made in the current
  window (`created_at >= week_start`), and never below 0. A refund of last week's deposit does not
  hand out extra allowance this week.
- Credited deposits keep counting toward `week_total` (only refunds give allowance back).
- The fee is fixed on the deposit at deposit time (`Deposit.fee`). Refunds always return the full
  `amount`.
- `quote(amount)` accepts 0 (returns `(0, 0)`), fails with `BadAmount` for negatives, `NotInit`
  before init. Fee rounds down.
- TTL: instance and every written persistent entry extended to 30 days (518,400 ledgers) when below
  29 days. A facility entry is also extended on each deposit so an active facility does not expire.
