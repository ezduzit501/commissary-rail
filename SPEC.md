# Commissary Rail — shared spec (lead owns this file)

Testnet demo for Stellar Hacks: Full Orbit. Families send money to a person inside a correctional
facility through a Soroban escrow. The facility (approved operator address) credits it to the
resident's commissary, or rejects it (refund). If the facility does nothing before a timeout,
the sender can reclaim. Fee is a tiny flat protocol fee in basis points (default 0, max 100 = 1%).
No real facility or real person names anywhere. Fake data only ("Demo County Facility", resident "RES-1042").

## Contract: `commissary_rail` (Rust, soroban-sdk 23.x, target wasm32v1-none)

Token: any SEP-41 token (we use the native XLM Stellar Asset Contract on testnet).
Amounts are i128 in stroops (7 decimals).

Storage types (#[contracttype]):
- `Config { admin: Address, token: Address, fee_bps: u32, fee_to: Address, timeout_ledgers: u32, next_id: u64 }`
- `Facility { name: String, operator: Address, settlement: Address, max_deposit: i128, weekly_cap: i128, active: bool }`
- `Resident { facility: Address, resident_id: String, display: String, total_credited: i128, week_start: u64, week_total: i128, active: bool }`
- `DepositStatus { Pending, Credited, Rejected, Reclaimed }`
- `Deposit { id: u64, sender: Address, facility: Address, resident_id: String, amount: i128, fee: i128, memo: String, status: DepositStatus, created_ledger: u32, created_at: u64, settled_at: u64 }`
- DataKey enum: Config, Facility(Address), Resident(Address, String), Deposit(u64), ResidentDeposits(Address, String) -> Vec<u64>, SenderDeposits(Address) -> Vec<u64>, Approved(Address, String, Address) -> bool

Functions:
- `init(admin, token, fee_bps: u32, fee_to: Address, timeout_ledgers: u32)` once; admin.require_auth(); fee_bps <= 100
- `register_facility(facility: Address, name: String, settlement: Address, max_deposit: i128, weekly_cap: i128)` admin auth. `facility` is the operator address and the key.
- `enroll_resident(facility: Address, resident_id: String, display: String)` facility.require_auth()
- `approve_sender(facility: Address, resident_id: String, sender: Address)` facility auth (approved visitor/sender list, like real facilities)
- `revoke_sender(facility, resident_id, sender)` facility auth
- `deposit(sender: Address, facility: Address, resident_id: String, amount: i128, memo: String) -> u64` sender auth; requires facility active, resident active, sender approved, 0 < amount <= max_deposit, rolling 7-day (604800s, based on ledger timestamp) week_total + amount <= weekly_cap. fee = amount*fee_bps/10000. Transfers amount (incl. fee) from sender to contract. Status Pending. Emits event.
- `credit(facility: Address, deposit_id: u64)` facility auth, must be Pending and match facility. Transfers (amount - fee) to facility.settlement, fee to fee_to (if >0). Resident.total_credited += amount - fee. Status Credited. Emits event (this is the receipt).
- `reject(facility: Address, deposit_id: u64, reason: String)` facility auth, Pending only. Refund full amount to sender; week_total -= amount. Status Rejected.
- `reclaim(sender: Address, deposit_id: u64)` sender auth, Pending only, current ledger >= created_ledger + timeout_ledgers. Refund full amount; week_total -= amount. Status Reclaimed.
- Views: `get_config() -> Config`, `get_facility(facility) -> Facility`, `get_resident(facility, resident_id) -> Resident`, `get_deposit(id) -> Deposit`, `resident_deposits(facility, resident_id) -> Vec<u64>`, `sender_deposits(sender) -> Vec<u64>`, `is_approved(facility, resident_id, sender) -> bool`, `quote(amount: i128) -> (i128 /*fee*/, i128 /*net*/)`
- Errors: #[contracterror] enum Error { AlreadyInit=1, NotInit=2, BadFee=3, NoFacility=4, FacilityInactive=5, NoResident=6, NotApproved=7, BadAmount=8, OverMax=9, OverWeeklyCap=10, NoDeposit=11, NotPending=12, WrongFacility=13, TooEarly=14, Exists=15 }
- Events: topics (symbol_short!("deposit"|"credit"|"reject"|"reclaim"), id) data = (amount, fee, facility, resident_id)
- Extend TTL on persistent entries when written (instance + persistent, ~ 30 days).

Front end calls these via @stellar/stellar-sdk contract.Client (spec from the wasm), so arg names above are the API.
