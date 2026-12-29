# AGENTS.md: Commissary Rail

For judges and coding agents verifying this Stellar Hacks: Full Orbit submission.

## How to run

Live demo: https://commissary-rail.vercel.app

Local contract check:

```bash
cd escrow/commissary_rail
cargo test
```

Local front end, from the repo root:

```bash
npx serve web
```

Environment variables: none required. Do not add secrets, seed phrases, or private keys to this repo or to any command you run from it. Testnet only, no real money.

## Stellar proof

Stellar testnet reference contract `CCASU6RTQUVJWFWGUZ5RUMPWSWZ75PZXD2VOQFH3MERENY447ZQPNGQK`. Transaction hashes are in README.md and `deployments/testnet.json`. Explorer: https://stellar.expert/explorer/testnet/contract/CCASU6RTQUVJWFWGUZ5RUMPWSWZ75PZXD2VOQFH3MERENY447ZQPNGQK

## Honest limits

Testnet proof of concept. Fictional facility and resident. No real money and no facility, vendor, agency, or mainnet integration is claimed.

## Video

Demo videos are optional for this hackathon. No YouTube or Vimeo link is claimed in this repo unless the README lists one. Any `demo-60s.mp4` file in the repo root is a local demo file, not a hosted video link.
