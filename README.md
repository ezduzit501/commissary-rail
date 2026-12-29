# Commissary Rail

Send money inside without the 20 to 30 percent cut.

Families send money to someone inside through a Soroban escrow at near-zero network fees, instead of JPay-style services taking 20 to 30 percent. Deposit, hold, release to the facility account, or refund. Every step leaves a receipt.

## Contract
- Network: Stellar testnet
- Contract ID: `CAWJ3PVXIGXQEUR6XSZ4CQV6NZP7XRCIYQJOCS57ECVQFLJDIRNYNQZF`
- Explorer: https://stellar.expert/explorer/testnet/contract/CAWJ3PVXIGXQEUR6XSZ4CQV6NZP7XRCIYQJOCS57ECVQFLJDIRNYNQZF
- Functions: deposit(from, amount, receipt_hash), release(amount), refund(amount), held(), paid(), receipts()

## Front end
One page in `public/index.html`. Open it, contract ID is shown, demo flow is deposit, receipt, release.

## Video
60-second demo script in `VIDEO.md`.

## Honest scope
Testnet proof of concept built during Stellar Hacks: Full Orbit by James Hensley, Reclaimed Ventures. No real money, no facility, court, agency, or mainnet integration claimed.
