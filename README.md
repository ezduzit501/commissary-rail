# Commissary Rail

<img src="media-generation-logo-pro-0-ab69fe50-5149-4a3f-859f-c14bbc081671.webp" alt="Commissary Rail logo" width="140">

**Send money inside without losing a fifth of it to fees.**

Families send money to someone in a correctional facility through a Soroban escrow on Stellar. The money waits in the contract until the facility credits it to the person's commissary. If the facility rejects it, the family gets every stroop back. If the facility does nothing, the family can reclaim it after a timeout. Every step is an on-chain event, so every deposit has a permanent receipt.

- **Live demo:** https://commissary-rail.vercel.app
- **Reference contract (testnet):** [`CCASU6RTQUVJWFWGUZ5RUMPWSWZ75PZXD2VOQFH3MERENY447ZQPNGQK`](https://stellar.expert/explorer/testnet/contract/CCASU6RTQUVJWFWGUZ5RUMPWSWZ75PZXD2VOQFH3MERENY447ZQPNGQK)
- **Built for:** Stellar Hacks: Full Orbit (December 2026)

> Testnet demo. No real money moves. The facility ("Demo County Facility") and resident ("RES-1042") are fictional. Not affiliated with any correctional facility or payment vendor.

## Judge quickstart (3 minutes)

1. **Live:** open https://commissary-rail.vercel.app and press **Start demo**. Your browser deploys your own copy of the contract on testnet, then you play the family and the facility.
2. **Tests:** `cd escrow/commissary_rail && cargo test` runs 38 contract tests. No keys or env vars.
3. **Same code as on chain:** the release build in that folder (command in Reproducible build below) produces wasm SHA-256 `2e8f3213…316e`, the exact wasm hash of the reference contract below. `sha256sum -c artifacts/SHA256SUMS` checks the committed copy.
4. **Proof:** open the reference contract on stellar.expert and match the transactions in the table below.

5. **Video:** https://youtu.be/r0ECjy-i76E Secondary MP4: `demo-60s.mp4` in this repo is a captioned walkthrough of the live demo and the testnet explorer.

## The problem

Most state prisons contract one or two private vendors to move money from families to people inside. The Prison Policy Initiative found the average fee is about **19% on a $20 online transfer** and 12% on $50 ([PPI, Nov 2021](https://www.prisonpolicy.org/blog/2021/11/09/moneytransfers/)). The people paying are usually the families with the least to spare.

## What Commissary Rail does

| Step | Who signs | What happens on chain |
|---|---|---|
| Register facility | Platform admin | Facility operator, settlement account, per-deposit max and 7-day cap |
| Enroll resident, approve sender | Facility operator | Approved-sender list, like a real facility's visitor/sender approval |
| `deposit` | Family | XLM moves from the family into the escrow. Status `Pending`. Receipt event |
| `credit` | Facility operator | Net amount goes to the facility settlement account (the commissary trust account), 0.10% protocol fee to the fee address. Resident's lifetime total updates |
| `reject` | Facility operator | Full refund to the family, with a reason in the event |
| `reclaim` | Family | If still pending after the timeout, the family takes it back. Money is never stuck |

Total cost to the family: the 0.10% protocol fee plus Stellar network and storage fees, about 0.08 test XLM or less per deposit on testnet today.

## Verified on Stellar testnet

Reference deployment run from `web/deploy.html` on 2026-12-29. Full record in [`deployments/testnet.json`](deployments/testnet.json).

- Contract: `CCASU6RTQUVJWFWGUZ5RUMPWSWZ75PZXD2VOQFH3MERENY447ZQPNGQK`
- Wasm hash: `2e8f3213b4c0342db7e0e0003479baef85f93672f3636362dd2b00dcef70316e`
- Token: native XLM Stellar Asset Contract `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC`

| Step | Transaction |
|---|---|
| Upload wasm | [6e6c7c0e…0991](https://stellar.expert/explorer/testnet/tx/6e6c7c0e8dead716e4298f8640e75fbe6b66ea381c9de0a43346b4b58d8d0991) |
| Deploy instance | [35a115bf…f0e3](https://stellar.expert/explorer/testnet/tx/35a115bf12090b955538e32118004443796ba1dd5278608d2a72d878a4d7f0e3) |
| `init` | [eb5f5b7f…9028](https://stellar.expert/explorer/testnet/tx/eb5f5b7f4e2eb342e96a0ec87086a4e56bb48e5dff1cbc0be829f1912bfd9028) |
| `register_facility` | [2b2fef2c…3572](https://stellar.expert/explorer/testnet/tx/2b2fef2c68c98055c8039c2f11524af09c09368168e607f87214524dde623572) |
| `enroll_resident` | [7d5e6731…f076](https://stellar.expert/explorer/testnet/tx/7d5e67311021eb6436011f843ae37f6825040653006ed7a8ba1696207998f076) |
| `approve_sender` | [df11b45c…27b8](https://stellar.expert/explorer/testnet/tx/df11b45c904b9d150ce9ee6a74e5db6355ad86f3c3f24d71784320b5e92727b8) |
| `deposit` #1, 50 XLM | [60e7fdcb…1ce0](https://stellar.expert/explorer/testnet/tx/60e7fdcbbac811fc6f71766c6b1a78638389aafbe4f51af1b76cc8033d161ce0) |
| `credit` #1 | [acbdee26…d6d2](https://stellar.expert/explorer/testnet/tx/acbdee26974c8ae9a77180d3d14b8503e356e3e3cf0a76f7e4fce7d4f055d6d2) |
| `deposit` #2, 25 XLM | [2bded99b…27e2](https://stellar.expert/explorer/testnet/tx/2bded99b2c9bf1fcee9b4c858cb994f22bb671549ff6b9c68287410c2f0027e2) |
| `reject` #2 (refund) | [d3825a28…3994](https://stellar.expert/explorer/testnet/tx/d3825a28fd3a1046d66eaea149d1eb44e3abb1b3ce5d43a7865ff52d31ab3994) |
| `deposit` #3, 10 XLM (left pending) | [c1bf024d…5e18](https://stellar.expert/explorer/testnet/tx/c1bf024d72271efa6df233b7d120f6fe4f67f746d6b6ec2eba89935fd2355e18) |

Result: the resident's commissary shows 49.95 XLM credited (50 minus the 0.10% fee), deposit #2 was refunded in full, and deposit #3 is reclaimable by the family after 60 ledgers.

The reclaim path was also run from the live site on a visitor instance (`CC2VUDRSQJTSZZE6CNSDQGXAQLZO4EZBHFT6ZRLTPUMN6ZIE24GIJMWQ`): an early reclaim was refused with `Too early to reclaim (#14)`, and after the timeout the family took back the full 25 XLM in [afaa8259…7ecc](https://stellar.expert/explorer/testnet/tx/afaa8259ed7928a86bf5ca5fabdbb2a4c00399421518e914e072796208777ecc).

### Reproducible build

The wasm the reference contract runs is the wasm this repo builds. A clean `cargo build --target wasm32v1-none --release` in `escrow/commissary_rail/` (Rust 1.100.1, pinned in `rust-toolchain.toml`, and soroban-sdk 23.5.3 from the committed `Cargo.lock`) gives SHA-256 `2e8f3213b4c0342db7e0e0003479baef85f93672f3636362dd2b00dcef70316e`. That matches the `wasmHash` in `deployments/testnet.json` and the committed `artifacts/commissary_rail.wasm`. Checked from two different folders on 2026-12-30. Two things change the bytes, so both are fixed: the Rust version (pinned) and the path of cargo's registry, which is embedded in the wasm. The reference build used `/root/.cargo`. From any other cargo home, build with:

```bash
RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/root/.cargo" cargo build --target wasm32v1-none --release
```

CI runs exactly this on every push and checks the hash.

## Try it yourself

Open https://commissary-rail.vercel.app and press **Start demo**. Your browser makes four throwaway testnet keys (admin, facility, settlement, family), funds them from friendbot, and deploys **your own instance** of the contract from the uploaded wasm hash. Then you can play both sides: send as the family, credit or reject as the facility, and reclaim a pending deposit after about 5 minutes. No wallet extension needed. Keys stay in your browser's local storage.

## Repo layout

```
escrow/commissary_rail/   Soroban contract (Rust, soroban-sdk 23.5.3) + 38 unit tests
  src/lib.rs              contract entry points
  src/types.rs            Config, Facility, Resident, Deposit, DepositStatus
  src/storage.rs          keys and TTL handling
  src/events.rs           receipt events
  src/error.rs            error codes
  src/test.rs             tests
escrow/CONTRACT_NOTES.md  every function, in plain words
web/                      static front end (no build step) + deploy.html
artifacts/                committed release wasm + SHA256SUMS
deployments/testnet.json  reference deployment record
proofs/                   record of the first 48-line prototype deployment (code removed, see below)
```

The first prototype (a 48-line deposit/release/refund escrow, contract `CAWJ3PVX…NQZF`) was replaced by the contract in `escrow/` on Dec 29. Its code is in git history. Its deployment record is kept in `proofs/v0-prototype-2026-12-29.json` for transparency. It is not the contract this submission is judged on.

## Build and test

```bash
rustup target add wasm32v1-none
cd escrow/commissary_rail
cargo test                                         # 38 tests
cargo build --target wasm32v1-none --release       # target/wasm32v1-none/release/commissary_rail.wasm
```

Run the front end locally with any static server, for example `npx serve web`, then open `/` for the app or `/deploy` to make a fresh reference deployment.

## Contract API

| Function | Auth | Purpose |
|---|---|---|
| `init(admin, token, fee_bps, fee_to, timeout_ledgers)` | admin | One-time setup. `fee_bps` capped at 100 (1%) |
| `register_facility(facility, name, settlement, max_deposit, weekly_cap)` | admin | Add a facility |
| `set_facility_active(facility, active)` | admin | Pause a facility |
| `enroll_resident(facility, resident_id, display)` | facility | Add a resident |
| `set_resident_active(facility, resident_id, active)` | facility | Pause a resident |
| `approve_sender` / `revoke_sender(facility, resident_id, sender)` | facility | Approved-sender list |
| `deposit(sender, facility, resident_id, amount, memo) -> id` | sender | Escrow funds |
| `credit(facility, deposit_id)` | facility | Release to commissary |
| `reject(facility, deposit_id, reason)` | facility | Refund in full |
| `reclaim(sender, deposit_id)` | sender | Take back after timeout |
| `quote(amount) -> (fee, net)` and getters | none | Read-only views |

Limits enforced on chain: approved sender only, per-deposit max, rolling 7-day cap per resident. Errors come back as `Error(Contract, #N)`; the codes are in `escrow/commissary_rail/src/error.rs`.

## Stellar tech used

- Soroban smart contracts (Rust, `soroban-sdk` 23.5.3, `wasm32v1-none` target)
- Native XLM through the Stellar Asset Contract (SEP-41 token interface), so any SEP-41 asset such as testnet USDC works the same way
- Stellar RPC (`soroban-testnet.stellar.org`) for simulation, submission and reads
- `@stellar/stellar-sdk` 17.5.0 in the browser, Friendbot for test funds
- Contract upload and instance creation from the browser (`uploadContractWasm`, `createCustomContract`)

## What's next

- Swap XLM for a USD stablecoin so families see dollars in and dollars out
- Facility settlement through an anchor (SEP-24/31) so the commissary trust account receives fiat
- Fee-sponsored sends (fee-bump transactions) so families never need to hold XLM
- Pilot with one county jail and a reentry nonprofit

## Honest scope

Testnet proof of concept built during Stellar Hacks: Full Orbit by James Hensley, Reclaimed Ventures. No real money, no facility, court, agency or mainnet integration is claimed. Fee figures for current vendors come from the Prison Policy Initiative study linked above.

## Organizer checklist

- Public repo with full source: this repo. Contract source is in `escrow/commissary_rail/src/`, front end source is in `web/`.
- Who it is for: families sending money to someone in a correctional facility, and the facility operator who credits or rejects each deposit.
- How it works: see "What Commissary Rail does" and "Contract API" above.
- Stellar proof: reference contract `CCASU6RTQUVJWFWGUZ5RUMPWSWZ75PZXD2VOQFH3MERENY447ZQPNGQK` on Stellar testnet, with upload, deploy, init, deposit, credit, reject, and reclaim transaction hashes in the table above and in `deployments/testnet.json`.
- Live link: https://commissary-rail.vercel.app
- Video: `demo-60s.mp4` in this repo is a walkthrough built from screenshots of the live demo and the testnet explorer. `VIDEO.md` has the shot list. YouTube: https://youtu.be/r0ECjy-i76E (MP4 secondary).
- Unfinished or mocked: testnet only, fictional facility and resident, no real money, no facility, vendor, agency, or mainnet integration. The live demo deploys a fresh visitor instance from the uploaded wasm hash with throwaway browser keys.

## How to run

Environment variables: none required. No secrets are needed to read the code, run the tests, or use the live demo.

```bash
# Contract tests and build
rustup target add wasm32v1-none
cd escrow/commissary_rail
cargo test
cargo build --target wasm32v1-none --release

# Front end locally, from the repo root
npx serve web
```

Then open the local URL the static server prints. Or skip local setup and use the live demo: https://commissary-rail.vercel.app

```bash
# Check the committed wasm is the deployed wasm
sha256sum -c artifacts/SHA256SUMS
```
