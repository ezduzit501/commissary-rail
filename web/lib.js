// Commissary Rail: browser chain helpers (Stellar testnet, Soroban RPC).
// Loaded after the UMD build of @stellar/stellar-sdk, which exposes window.StellarSdk.
// Every key here is a throwaway testnet key generated in the visitor's browser.
(function () {
  const S = window.StellarSdk;
  const CFG = window.CR_CONFIG;
  const rpc = new S.rpc.Server(CFG.rpcUrl);
  const STROOPS = 10_000_000n;

  const xlmToStroops = (x) => {
    const [w, f = ""] = String(x).trim().split(".");
    return BigInt(w || "0") * STROOPS + BigInt((f + "0000000").slice(0, 7));
  };
  const stroopsToXlm = (s) => {
    s = BigInt(s);
    const neg = s < 0n; if (neg) s = -s;
    const w = s / STROOPS, f = (s % STROOPS).toString().padStart(7, "0").replace(/0+$/, "");
    return (neg ? "-" : "") + w.toString() + (f ? "." + f : "");
  };

  const tokenId = () => S.Asset.native().contractId(CFG.passphrase);

  // ---- arg helpers -------------------------------------------------------
  const A = {
    addr: (a) => new S.Address(a).toScVal(),
    str: (s) => S.nativeToScVal(String(s), { type: "string" }),
    i128: (n) => S.nativeToScVal(BigInt(n), { type: "i128" }),
    u64: (n) => S.nativeToScVal(BigInt(n), { type: "u64" }),
    u32: (n) => S.nativeToScVal(Number(n), { type: "u32" }),
    bool: (b) => S.xdr.ScVal.scvBool(!!b),
  };

  // ---- keys --------------------------------------------------------------
  function loadKeys(ns) {
    try { return JSON.parse(localStorage.getItem("cr:" + ns) || "null"); } catch { return null; }
  }
  function saveKeys(ns, obj) { localStorage.setItem("cr:" + ns, JSON.stringify(obj)); }
  function newKey() { const k = S.Keypair.random(); return { pub: k.publicKey(), sec: k.secret() }; }
  const kp = (k) => S.Keypair.fromSecret(k.sec);

  async function fund(pub) {
    // Friendbot gives 10,000 test XLM. A second call for a funded account errors; that's fine.
    try {
      const r = await fetch(CFG.friendbotUrl + "?addr=" + encodeURIComponent(pub));
      if (r.ok) return true;
    } catch (e) { /* fall through */ }
    try { await rpc.getAccount(pub); return true; } catch { throw new Error("Friendbot could not fund " + pub); }
  }

  // ---- submit ------------------------------------------------------------
  async function submit(key, op) {
    const signer = kp(key);
    const account = await rpc.getAccount(signer.publicKey());
    const tx = new S.TransactionBuilder(account, { fee: "1000000", networkPassphrase: CFG.passphrase })
      .addOperation(op).setTimeout(120).build();
    const prepared = await rpc.prepareTransaction(tx);
    prepared.sign(signer);
    const sent = await rpc.sendTransaction(prepared);
    if (sent.status === "ERROR") throw new Error("send failed: " + JSON.stringify(sent.errorResult));
    const hash = sent.hash;
    for (let i = 0; i < 60; i++) {
      await new Promise((r) => setTimeout(r, 1500));
      const res = await rpc.getTransaction(hash);
      if (res.status === "SUCCESS") {
        let value = null;
        try { value = res.returnValue ? S.scValToNative(res.returnValue) : null; } catch { value = null; }
        return { hash, value, ledger: res.ledger, raw: res };
      }
      if (res.status === "FAILED") throw new Error("tx failed " + hash);
    }
    throw new Error("timed out waiting for " + hash);
  }

  function call(contractId, fn, args) {
    return S.Operation.invokeContractFunction({ contract: contractId, function: fn, args });
  }

  async function invoke(key, contractId, fn, args = []) {
    return submit(key, call(contractId, fn, args));
  }

  // Read-only call via simulation. `pub` must be an existing (funded) account.
  async function view(pub, contractId, fn, args = []) {
    const account = await rpc.getAccount(pub);
    const tx = new S.TransactionBuilder(account, { fee: "100", networkPassphrase: CFG.passphrase })
      .addOperation(call(contractId, fn, args)).setTimeout(30).build();
    const sim = await rpc.simulateTransaction(tx);
    if (S.rpc.Api.isSimulationError(sim)) throw new Error(prettyError(sim.error));
    return S.scValToNative(sim.result.retval);
  }

  async function uploadWasm(key, bytes) {
    const r = await submit(key, S.Operation.uploadContractWasm({ wasm: bytes }));
    const hex = Array.from(new Uint8Array(r.value)).map((b) => b.toString(16).padStart(2, "0")).join("");
    return { hash: r.hash, wasmHash: hex };
  }

  async function deployInstance(key, wasmHashHex) {
    const salt = new Uint8Array(32); crypto.getRandomValues(salt);
    const wasmHash = new Uint8Array(wasmHashHex.match(/../g).map((h) => parseInt(h, 16)));
    const r = await submit(key, S.Operation.createCustomContract({
      address: new S.Address(key.pub), wasmHash, salt,
    }));
    return { hash: r.hash, contractId: r.value };
  }

  async function xlmBalance(pub) {
    return view(pub, tokenId(), "balance", [A.addr(pub)]);
  }

  const ERRORS = {
    1: "Already initialized", 2: "Not initialized", 3: "Fee too high", 4: "Unknown facility",
    5: "Facility paused", 6: "Unknown or inactive resident", 7: "Sender not on approved list",
    8: "Bad amount", 9: "Over facility max per deposit", 10: "Over weekly cap for this resident",
    11: "No such deposit", 12: "Deposit already settled", 13: "Wrong facility",
    14: "Too early to reclaim", 15: "Already exists",
  };
  function prettyError(e) {
    const m = String(e && e.message ? e.message : e).match(/Error\(Contract, #(\d+)\)/);
    return m ? `${ERRORS[m[1]] || "Contract error"} (#${m[1]})` : String(e && e.message ? e.message : e);
  }

  // Full setup of one escrow instance: init, register a facility, enroll one resident,
  // approve one family sender. Returns tx hashes for every step.
  async function setupInstance({ admin, facility, settlement, family, wasmHash, log = () => {} }) {
    const txs = {};
    log("Deploying a contract instance from the uploaded wasm…");
    const d = await deployInstance(admin, wasmHash); txs.deploy = d.hash;
    const id = d.contractId;
    log("Contract " + id);
    log("init: XLM token, 0.10% fee, reclaim after 60 ledgers (~5 min)");
    txs.init = (await invoke(admin, id, "init", [A.addr(admin.pub), A.addr(tokenId()), A.u32(10), A.addr(admin.pub), A.u32(60)])).hash;
    log("register_facility: Demo County Facility");
    txs.register_facility = (await invoke(admin, id, "register_facility", [
      A.addr(facility.pub), A.str("Demo County Facility (fictional)"), A.addr(settlement.pub),
      A.i128(xlmToStroops(500)), A.i128(xlmToStroops(1000)),
    ])).hash;
    log("enroll_resident: RES-1042");
    txs.enroll_resident = (await invoke(facility, id, "enroll_resident", [A.addr(facility.pub), A.str("RES-1042"), A.str("Resident R.")])).hash;
    log("approve_sender: family wallet");
    txs.approve_sender = (await invoke(facility, id, "approve_sender", [A.addr(facility.pub), A.str("RES-1042"), A.addr(family.pub)])).hash;
    return { contractId: id, txs };
  }

  window.CR = {
    S, CFG, rpc, A, xlmToStroops, stroopsToXlm, tokenId, loadKeys, saveKeys, newKey, fund,
    submit, invoke, view, uploadWasm, deployInstance, setupInstance, xlmBalance, prettyError, ERRORS,
    txUrl: (h) => CFG.explorer + "/tx/" + h,
    contractUrl: (c) => CFG.explorer + "/contract/" + c,
    accountUrl: (a) => CFG.explorer + "/account/" + a,
  };
})();
