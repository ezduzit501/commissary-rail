# Front end notes for the lead

Files: `index.html`, `app.js`, `style.css`. No build step. `index.html` loads `config.js`, then injects
`CR_CONFIG.sdkUrl`, then `lib.js`, then `app.js`. If the SDK fails to load, `app.js` still loads (fee
calculator works) and the demo panel shows an error.

## Config the page expects
`CR_CONFIG.CANONICAL` (null hides the Reference section and disables Start demo with a notice):
```js
CANONICAL: {
  contractId: "C...",          // reference instance, linked to the explorer
  wasmHash: "64 hex chars",    // REQUIRED for the demo: setupInstance deploys from it
  txs: { upload_wasm: "hash", deploy: "hash", init: "hash" /* any names */ },
  admin: "G...",               // optional
  facility: "G...",            // optional
}
```
Tx names are shown with `_` replaced by spaces.

## Fee source
`<span id="fee-source"></span>` sits at the end of the fee calculator fine print. Put a link in it.

## localStorage
- `cr:demo` keys (via `CR.saveKeys("demo", ...)`), `cr:demo-instance` `{contractId, txs, createdAt}`,
  `cr:demo-txs` `{ [depositId]: { deposit, credit, reject, reclaim } }`. Reset clears all three.
- If setup fails partway, keys are kept, so Start demo again reuses them (funding is idempotent).

## Suggested lib.js changes (optional, not required)
1. `setupInstance` calls `log(msg)` with text only, so the page links the tx hashes after setup
   finishes. If `log` also got the hash, e.g. `log(msg, hash)` after each confirmed step, the live log
   could link each tx as it lands. app.js would only need its `log:` callback to pass `{ tx: hash }`.
2. The reclaim countdown assumes about 5 seconds per ledger and reads `timeout_ledgers` from
   `get_config` (60 in `setupInstance`), so no change is needed if you change the timeout.

## Tested
`node --check app.js` passes. A jsdom run with a mocked `window.CR` (in-memory contract) went through
start, quote, deposit, over-max error (#9), credit, early reclaim error (#14), reclaim after timeout,
receipts table and reset. Not tested against real testnet from this machine.
