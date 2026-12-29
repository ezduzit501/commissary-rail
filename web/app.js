// Commissary Rail: page logic. Plain JS, no build step.
// Every chain call goes through window.CR (lib.js). The fee calculator works without it.
(function () {
  "use strict";

  const $ = (sel, root) => (root || document).querySelector(sel);
  const CFG = window.CR_CONFIG || {};
  const CR = window.CR || null;

  const NS = "demo";
  const INST_KEY = "cr:demo-instance";
  const TX_KEY = "cr:demo-txs";
  const RES_ID = "RES-1042";
  const ROLES = [
    ["admin", "Admin", "Deploys and configures the contract"],
    ["facility", "Facility operator", "Credits or rejects deposits"],
    ["settlement", "Facility settlement", "Receives credited funds"],
    ["family", "Family", "Approved sender"],
  ];

  // ---------- small DOM helper (textContent only, never innerHTML with data) ----------
  function h(tag, attrs, ...kids) {
    const n = document.createElement(tag);
    if (attrs) {
      for (const [k, v] of Object.entries(attrs)) {
        if (v === null || v === undefined || v === false) continue;
        if (k === "class") n.className = v;
        else if (k === "text") n.textContent = v;
        else if (k.startsWith("on") && typeof v === "function") n.addEventListener(k.slice(2), v);
        else n.setAttribute(k, v === true ? "" : String(v));
      }
    }
    for (const kid of kids.flat()) {
      if (kid === null || kid === undefined || kid === false) continue;
      n.appendChild(typeof kid === "string" ? document.createTextNode(kid) : kid);
    }
    return n;
  }
  const short = (s) => (s && s.length > 14 ? s.slice(0, 6) + "..." + s.slice(-6) : String(s || ""));
  const extLink = (href, text, title) =>
    h("a", { href, target: "_blank", rel: "noopener noreferrer", title: title || null }, text);

  function loadJSON(key) {
    try { return JSON.parse(localStorage.getItem(key) || "null"); } catch (e) { return null; }
  }
  function saveJSON(key, v) { localStorage.setItem(key, JSON.stringify(v)); }

  function errText(e) {
    if (CR && CR.prettyError) return CR.prettyError(e);
    return String(e && e.message ? e.message : e);
  }

  // Button busy state with spinner. Returns the fn result; rethrows errors.
  async function busy(btn, fn) {
    if (!btn) return fn();
    btn.disabled = true;
    btn.classList.add("busy");
    btn.setAttribute("aria-busy", "true");
    try { return await fn(); } finally {
      btn.disabled = false;
      btn.classList.remove("busy");
      btn.removeAttribute("aria-busy");
    }
  }

  // ======================================================================
  // 2. Fee calculator (pure math, no chain)
  // ======================================================================
  function initFeeCalc() {
    const amt = $("#fc-amount"), fee = $("#fc-fee"), pct = $("#fc-pct");
    if (!amt || !fee || !pct) return;
    const usd = (x, max) => "$" + x.toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: max || 2 });
    const usdSmall = (x) => (x > 0 && x < 0.01 ? "< $0.01" : usd(x, 3));
    const pctFmt = (x) => (x * 100).toLocaleString("en-US", { maximumFractionDigits: 1 }) + "%";

    function render() {
      const a = Math.max(0, parseFloat(amt.value) || 0);
      const f = Math.max(0, parseFloat(fee.value) || 0);
      const p = Math.max(0, parseFloat(pct.value) || 0) / 100;
      $("#fc-fee-val").textContent = usd(f);
      $("#fc-pct-val").textContent = pctFmt(p);

      const vendor = f + a * p;
      const rail = a * 0.001; // 0.10% protocol fee; network fee shown separately as < $0.01
      $("#fc-vendor-fee").textContent = usd(vendor);
      $("#fc-vendor-pct").textContent = a > 0 ? pctFmt(vendor / a) : "n/a";
      $("#fc-cr-fee").textContent = usdSmall(rail);
      $("#fc-vendor-year").textContent = usd(vendor * 52);
      $("#fc-cr-year").textContent = usdSmall(rail * 52);

      const top = Math.max(vendor, rail, 0.0001);
      $("#fc-vendor-bar").style.width = (vendor / top) * 100 + "%";
      $("#fc-cr-bar").style.width = Math.max(0.5, (rail / top) * 100) + "%";

      const save = (vendor - rail) * 52;
      $("#fc-save").textContent = a > 0 && save > 0
        ? "Sending " + usd(a) + " every week, that is about " + usd(save) + " a year that stays with the family."
        : "";
    }
    [amt, fee, pct].forEach((i) => i.addEventListener("input", render));
    render();
  }

  // ======================================================================
  // 5. Reference deployment (read only)
  // ======================================================================
  function initReference() {
    const C = CFG.CANONICAL;
    const sec = $("#reference");
    if (!C || !sec) return;
    const base = CFG.explorer || "https://stellar.expert/explorer/testnet";
    const contractUrl = (c) => (CR ? CR.contractUrl(c) : base + "/contract/" + c);
    const accountUrl = (a) => (CR ? CR.accountUrl(a) : base + "/account/" + a);
    const txUrl = (t) => (CR ? CR.txUrl(t) : base + "/tx/" + t);

    const list = $("#ref-list");
    const row = (k, v) => list.appendChild(h("div", null, h("dt", { text: k }), h("dd", null, v)));
    if (C.contractId) row("Contract", extLink(contractUrl(C.contractId), C.contractId));
    if (C.wasmHash) row("Wasm hash", h("code", { text: C.wasmHash }));
    if (C.admin) row("Admin", extLink(accountUrl(C.admin), C.admin));
    if (C.facility) row("Facility operator", extLink(accountUrl(C.facility), C.facility));

    const txs = $("#ref-txs");
    const entries = Object.entries(C.txs || {});
    if (!entries.length) txs.appendChild(h("li", null, h("span", { class: "k", text: "None listed" })));
    for (const [name, hash] of entries) {
      txs.appendChild(h("li", null, h("span", { class: "k", text: name.replace(/_/g, " ") }), extLink(txUrl(hash), hash)));
    }
    sec.hidden = false;
  }

  // ======================================================================
  // 3 and 4. Live demo
  // ======================================================================
  let keys = null;      // { admin, facility, settlement, family } each { pub, sec }
  let inst = null;      // { contractId, txs, createdAt }
  let txmap = {};       // { [depositId]: { deposit, credit, reject, reclaim } }
  const depCache = {};  // settled deposits never change, so cache them
  let config = null;    // get_config result (timeout_ledgers etc.)
  let facilityRec = null;
  let latestLedger = null;
  let lastDeposits = [];
  let refreshing = null;
  let refreshAgain = false;

  // ---------- log ----------
  function log(msg, opts) {
    opts = opts || {};
    const list = $("#log");
    const t = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
    const m = h("span", { class: "m" }, msg);
    if (opts.tx && CR) m.append(" ", extLink(CR.txUrl(opts.tx), "tx " + short(opts.tx), opts.tx));
    if (opts.contract && CR) m.append(" ", extLink(CR.contractUrl(opts.contract), short(opts.contract), opts.contract));
    list.appendChild(h("li", { class: opts.kind || null }, h("span", { class: "t", text: t }), m));
    list.scrollTop = list.scrollHeight;
    $("#log-empty").hidden = true;
  }

  // ---------- progress ----------
  function progress(pct, text) {
    $("#progress").hidden = false;
    const p = Math.max(0, Math.min(100, Math.round(pct)));
    $("#progress-fill").style.width = p + "%";
    $("#progress-track").setAttribute("aria-valuenow", String(p));
    if (text) $("#progress-text").textContent = text;
  }

  // ---------- accounts panel ----------
  function renderAccounts(states) {
    const ul = $("#account-list");
    ul.textContent = "";
    if (!keys) { $("#accounts").hidden = true; return; }
    for (const [role, label, desc] of ROLES) {
      const k = keys[role];
      if (!k) continue;
      const st = states && states[role];
      ul.appendChild(h("li", null,
        h("span", { class: "role-name", text: label }),
        extLink(CR.accountUrl(k.pub), short(k.pub), k.pub),
        h("div", { class: "state" + (st === "funded" ? " ok" : ""), text: st ? st : desc })
      ));
    }
    const cl = $("#contract-line");
    if (inst && inst.contractId) {
      cl.textContent = "";
      cl.append("Your contract instance: ", extLink(CR.contractUrl(inst.contractId), inst.contractId));
      cl.hidden = false;
    } else cl.hidden = true;
    $("#accounts").hidden = false;
  }

  async function waitForAccount(pub, tries) {
    for (let i = 0; i < (tries || 12); i++) {
      try { await CR.rpc.getAccount(pub); return true; } catch (e) { await new Promise((r) => setTimeout(r, 1500)); }
    }
    return false;
  }

  // ---------- start ----------
  async function startDemo() {
    const C = CFG.CANONICAL;
    if (!C || !C.wasmHash) { $("#demo-unconfigured").hidden = false; return; }
    const btn = $("#btn-start");
    const resetBtn = $("#btn-reset");
    resetBtn.disabled = true;
    try {
      await busy(btn, async () => {
        // 1. keys (reuse if a previous run stopped partway)
        keys = CR.loadKeys(NS);
        if (!keys || !keys.admin || !keys.facility || !keys.settlement || !keys.family) {
          keys = { admin: CR.newKey(), facility: CR.newKey(), settlement: CR.newKey(), family: CR.newKey() };
          CR.saveKeys(NS, keys);
          log("Created 4 throwaway testnet keys in this browser.");
        } else {
          log("Reusing demo keys saved in this browser.");
        }
        progress(5, "Funding 4 accounts with free test XLM...");
        const states = {};
        ROLES.forEach(([r]) => (states[r] = "funding..."));
        renderAccounts(states);

        // 2. fund all four via Friendbot, in parallel, retry once sequentially
        let done = 0;
        const fundOne = async (role) => {
          await CR.fund(keys[role].pub);
          states[role] = "funded";
          done++;
          progress(5 + done * 8, "Funded " + done + " of 4 accounts.");
          renderAccounts(states);
          log("Funded " + role + " account.");
        };
        const results = await Promise.allSettled(ROLES.map(([r]) => fundOne(r)));
        for (let i = 0; i < results.length; i++) {
          if (results[i].status === "rejected") {
            const role = ROLES[i][0];
            log("Retrying funding for " + role + "...");
            await fundOne(role);
          }
        }
        progress(40, "Waiting for the network to see the new accounts...");
        for (const [r] of ROLES) {
          if (!(await waitForAccount(keys[r].pub))) throw new Error("The " + r + " account did not show up on testnet in time. Try again.");
        }

        // 3. deploy + configure this visitor's instance
        let step = 0;
        const res = await CR.setupInstance({
          admin: keys.admin, facility: keys.facility, settlement: keys.settlement, family: keys.family,
          wasmHash: C.wasmHash,
          log: (m) => { step++; progress(40 + step * 9, m); log(m); },
        });
        inst = { contractId: res.contractId, txs: res.txs, createdAt: Date.now() };
        saveJSON(INST_KEY, inst);
        const labels = { deploy: "Deployed contract", init: "init", register_facility: "register_facility", enroll_resident: "enroll_resident", approve_sender: "approve_sender" };
        for (const [name, hash] of Object.entries(res.txs || {})) log((labels[name] || name) + " confirmed.", { tx: hash, kind: "ok" });
        log("Your escrow is live.", { contract: inst.contractId, kind: "ok" });
        progress(100, "Done. Try a deposit below.");
        renderAccounts(states);
      });
      showRoles();
      await refresh();
      setTimeout(() => refresh(), 5000);
      doQuote(null);
      $("#roles").scrollIntoView({ behavior: "smooth", block: "start" });
    } catch (e) {
      log("Setup stopped: " + errText(e), { kind: "err" });
      progress(parseFloat($("#progress-fill").style.width) || 0, "Setup stopped. Press Start demo to try again. Your keys are kept, so funding is not repeated.");
    } finally {
      resetBtn.disabled = false;
      updateControls();
    }
  }

  function resetDemo() {
    if (keys || inst) {
      if (!window.confirm("Reset the demo? This forgets the throwaway keys and contract stored in this browser.")) return;
    }
    localStorage.removeItem("cr:" + NS);
    localStorage.removeItem(INST_KEY);
    localStorage.removeItem(TX_KEY);
    keys = null; inst = null; txmap = {}; config = null; facilityRec = null; lastDeposits = [];
    for (const k of Object.keys(depCache)) delete depCache[k];
    $("#roles").hidden = true;
    $("#progress").hidden = true;
    $("#accounts").hidden = true;
    $("#log").textContent = "";
    $("#log-empty").hidden = false;
    $("#log-empty").textContent = "Demo reset. Press Start demo to begin again.";
    updateControls();
  }

  function updateControls() {
    const has = !!(inst && inst.contractId);
    $("#btn-start").hidden = has;
    $("#btn-refresh").hidden = !has;
  }

  function showRoles() {
    $("#roles").hidden = false;
    $("#family-addr").textContent = "";
    $("#family-addr").append(extLink(CR.accountUrl(keys.family.pub), short(keys.family.pub), keys.family.pub));
    $("#facility-addr").textContent = "";
    $("#facility-addr").append(extLink(CR.accountUrl(keys.facility.pub), short(keys.facility.pub), keys.facility.pub));
    updateControls();
  }

  // ---------- chain reads ----------
  const statusOf = (s) => {
    if (Array.isArray(s)) return String(s[0]);
    if (s && typeof s === "object") return String(Object.keys(s)[0]);
    return String(s);
  };
  const fmt = (stroops) => {
    const s = CR.stroopsToXlm(stroops);
    const [w, f] = s.split(".");
    const neg = w.startsWith("-");
    const whole = Number(neg ? w.slice(1) : w).toLocaleString("en-US");
    return (neg ? "-" : "") + whole + (f ? "." + f : "");
  };
  const view = (fn, args) => CR.view(keys.family.pub, inst.contractId, fn, args || []);

  async function getDeposit(id) {
    const k = String(id);
    if (depCache[k]) return depCache[k];
    const d = await view("get_deposit", [CR.A.u64(id)]);
    d._status = statusOf(d.status);
    if (d._status !== "Pending") depCache[k] = d;
    return d;
  }

  function refresh() {
    if (refreshing) { refreshAgain = true; return refreshing; }
    refreshing = (async () => {
      do {
        refreshAgain = false;
        await refreshOnce();
      } while (refreshAgain);
    })().finally(() => { refreshing = null; });
    return refreshing;
  }

  async function refreshOnce() {
    if (!CR || !keys || !inst) return;
    const btn = $("#btn-refresh");
    btn.disabled = true; btn.classList.add("busy");
    try {
      const A = CR.A, fac = keys.facility.pub;
      const safe = (p) => p.then((v) => ({ ok: true, v }), (e) => ({ ok: false, e }));
      const [famBal, setBal, cfg, facR, res, sIds, rIds, appr, led] = await Promise.all([
        safe(CR.xlmBalance(keys.family.pub)),
        safe(CR.xlmBalance(keys.settlement.pub)),
        config ? Promise.resolve({ ok: true, v: config }) : safe(view("get_config")),
        safe(view("get_facility", [A.addr(fac)])),
        safe(view("get_resident", [A.addr(fac), A.str(RES_ID)])),
        safe(view("sender_deposits", [A.addr(keys.family.pub)])),
        safe(view("resident_deposits", [A.addr(fac), A.str(RES_ID)])),
        safe(view("is_approved", [A.addr(fac), A.str(RES_ID), A.addr(keys.family.pub)])),
        safe(CR.rpc.getLatestLedger()),
      ]);

      if (!cfg.ok && !facR.ok && !res.ok) {
        throw new Error("Could not read your contract (" + errText(cfg.e) + "). Testnet may have been reset. Press Reset demo, then Start demo.");
      }
      if (cfg.ok) config = cfg.v;
      if (facR.ok) facilityRec = facR.v;
      if (led.ok) latestLedger = led.v.sequence;

      $("#family-bal").textContent = famBal.ok ? fmt(famBal.v) : "unavailable";
      $("#settle-bal").textContent = setBal.ok ? fmt(setBal.v) : "unavailable";

      const ap = $("#family-approved");
      if (appr.ok) {
        ap.textContent = appr.v ? "Approved sender" : "Not approved";
        ap.className = "tag " + (appr.v ? "tag-ok" : "tag-bad");
      }

      if (facilityRec) {
        $("#dep-rules").textContent = "Facility rules: up to " + fmt(facilityRec.max_deposit) + " XLM per deposit, " +
          fmt(facilityRec.weekly_cap) + " XLM per resident per 7 days.";
        $("#res-cap").textContent = fmt(facilityRec.weekly_cap);
      }
      if (res.ok) {
        const r = res.v;
        $("#res-name").textContent = (r.display || "Resident") + " (" + r.resident_id + ")";
        $("#res-total").textContent = fmt(r.total_credited);
        $("#res-week").textContent = fmt(r.week_total);
        if (facilityRec) {
          const cap = BigInt(facilityRec.weekly_cap);
          const used = cap > 0n ? Number((BigInt(r.week_total) * 10000n) / cap) / 100 : 0;
          const fill = $("#cap-fill");
          fill.style.width = Math.min(100, used) + "%";
          fill.classList.toggle("high", used >= 80);
          $("#cap-track").setAttribute("aria-valuenow", String(Math.round(Math.min(100, used))));
        }
      }

      // Union of ids from both indexes, then fetch each deposit.
      const ids = new Map();
      for (const list of [sIds.ok ? sIds.v : [], rIds.ok ? rIds.v : []]) for (const id of list || []) ids.set(String(id), id);
      const deps = await Promise.all([...ids.values()].map((id) => getDeposit(id).catch(() => null)));
      lastDeposits = deps.filter(Boolean).sort((a, b) => (BigInt(b.id) > BigInt(a.id) ? 1 : -1));

      renderFamilyDeposits();
      renderPendingQueue();
      renderReceipts();
    } catch (e) {
      log("Refresh failed: " + errText(e), { kind: "err" });
    } finally {
      btn.disabled = false; btn.classList.remove("busy");
    }
  }

  // ---------- render: shared bits ----------
  function pill(status) {
    return h("span", { class: "pill pill-" + status.toLowerCase(), text: status });
  }
  function txLinks(id) {
    const t = txmap[String(id)] || {};
    const order = ["deposit", "credit", "reject", "reclaim"];
    const links = order.filter((k) => t[k]).map((k) => extLink(CR.txUrl(t[k]), k, t[k]));
    return links.length ? h("span", { class: "txs" }, links) : h("span", { class: "hint", text: "Made outside this browser" });
  }
  function reclaimHint(d) {
    if (!config || latestLedger === null) return "";
    const unlock = Number(d.created_ledger) + Number(config.timeout_ledgers);
    const left = unlock - latestLedger;
    if (left <= 0) return "Timeout passed. The family can reclaim this now.";
    const mins = Math.max(1, Math.round((left * 5) / 60));
    return "Reclaim opens at ledger " + unlock + ", about " + mins + " min from now (" + left + " ledgers).";
  }

  // ---------- render: family deposits ----------
  function renderFamilyDeposits() {
    const ul = $("#family-deposits");
    ul.textContent = "";
    const mine = lastDeposits.filter((d) => d.sender === keys.family.pub);
    $("#family-empty").hidden = mine.length > 0;
    for (const d of mine) {
      const err = h("p", { class: "dep-err", role: "alert" });
      const li = h("li", { class: "dep-item" },
        h("div", { class: "dep-top" },
          h("span", null, h("span", { class: "dep-id", text: "#" + d.id }), h("span", { class: "dep-amt", text: fmt(d.amount) + " XLM" })),
          pill(d._status)),
        h("p", { class: "dep-meta", text: (d.memo ? "\u201C" + d.memo + "\u201D. " : "") + "Fee " + fmt(d.fee) + " XLM" })
      );
      if (d._status === "Pending") {
        const hint = reclaimHint(d);
        const btn = h("button", { type: "button", class: "btn btn-ghost btn-sm", text: "Reclaim" });
        btn.addEventListener("click", () => doReclaim(d.id, btn, err));
        li.append(h("div", { class: "dep-actions" }, btn, hint ? h("span", { class: "hint", text: hint }) : null));
      }
      li.append(err);
      ul.appendChild(li);
    }
  }

  // ---------- render: facility pending queue ----------
  function renderPendingQueue() {
    const ul = $("#pending-queue");
    ul.textContent = "";
    const pending = lastDeposits
      .filter((d) => d._status === "Pending" && d.facility === keys.facility.pub)
      .sort((a, b) => (BigInt(a.id) > BigInt(b.id) ? 1 : -1));
    $("#pending-empty").hidden = pending.length > 0;
    for (const d of pending) {
      const err = h("p", { class: "dep-err", role: "alert" });
      const net = BigInt(d.amount) - BigInt(d.fee);
      const reasonId = "reason-" + d.id;
      const reason = h("input", { type: "text", id: reasonId, value: "Item not allowed this week", maxlength: "64", "aria-label": "Reason for rejecting deposit " + d.id });
      const credit = h("button", { type: "button", class: "btn btn-ok btn-sm", text: "Credit to commissary" });
      const reject = h("button", { type: "button", class: "btn btn-ghost btn-danger btn-sm", text: "Reject + refund" });
      credit.addEventListener("click", () => doCredit(d.id, credit, [reject], err));
      reject.addEventListener("click", () => doReject(d.id, reason.value, reject, [credit], err));
      ul.appendChild(h("li", { class: "dep-item" },
        h("div", { class: "dep-top" },
          h("span", null, h("span", { class: "dep-id", text: "#" + d.id }), h("span", { class: "dep-amt", text: fmt(d.amount) + " XLM" })),
          pill(d._status)),
        h("p", { class: "dep-meta", text: "Net to commissary " + fmt(net) + " XLM, fee " + fmt(d.fee) + " XLM. From " + short(d.sender) + (d.memo ? ". Memo: \u201C" + d.memo + "\u201D" : "") }),
        h("div", { class: "dep-actions" }, credit, reject, reason),
        err
      ));
    }
  }

  // ---------- render: receipts table ----------
  function renderReceipts() {
    const body = $("#receipts-body");
    body.textContent = "";
    const rows = lastDeposits.filter((d) => d.facility === keys.facility.pub && d.resident_id === RES_ID);
    $("#receipts-empty").hidden = rows.length > 0;
    for (const d of rows) {
      const net = BigInt(d.amount) - BigInt(d.fee);
      const created = Number(d.created_at) ? new Date(Number(d.created_at) * 1000).toLocaleString() : "";
      body.appendChild(h("tr", null,
        h("td", { class: "num", text: "#" + d.id }),
        h("td", { class: "num", text: fmt(d.amount) + " XLM" }),
        h("td", { class: "num", text: fmt(d.fee) }),
        h("td", { class: "num", text: d._status === "Credited" ? fmt(net) : "" }),
        h("td", null, pill(d._status)),
        h("td", { text: d.memo || "" }),
        h("td", { class: "num", text: created }),
        h("td", null, txLinks(d.id))
      ));
    }
  }

  // ---------- actions ----------
  function rememberTx(id, action, hash) {
    const k = String(id);
    txmap[k] = txmap[k] || {};
    txmap[k][action] = hash;
    saveJSON(TX_KEY, txmap);
  }

  function parseAmount() {
    const input = $("#dep-amount");
    const raw = String(input.value || "").trim().replace(/,/g, "");
    if (!/^\d+(\.\d{1,7})?$/.test(raw) || CR.xlmToStroops(raw) <= 0n) {
      input.setAttribute("aria-invalid", "true");
      throw new Error("Enter an amount in XLM, like 25 or 12.5 (up to 7 decimals).");
    }
    input.removeAttribute("aria-invalid");
    return CR.xlmToStroops(raw);
  }

  function setMsg(text, kind) {
    const m = $("#dep-msg");
    m.textContent = text || "";
    m.className = "form-msg" + (kind ? " " + kind : "");
  }

  let quoteSeq = 0;
  async function doQuote(btn) {
    const seq = ++quoteSeq;
    let stroops;
    try { stroops = parseAmount(); } catch (e) {
      $("#q-fee").textContent = "..."; $("#q-net").textContent = "...";
      if (btn) setMsg(e.message, "err");
      return;
    }
    const run = async () => {
      const [fee, net] = await view("quote", [CR.A.i128(stroops)]);
      if (seq !== quoteSeq) return;
      $("#q-fee").textContent = fmt(fee) + " XLM";
      $("#q-net").textContent = fmt(net) + " XLM";
      if (btn) setMsg("");
    };
    try { await (btn ? busy(btn, run) : run()); } catch (e) {
      if (seq === quoteSeq) setMsg("Quote failed: " + errText(e), "err");
    }
  }

  async function doSend(ev) {
    if (ev) ev.preventDefault();
    const btn = $("#btn-send");
    let stroops;
    try { stroops = parseAmount(); } catch (e) { setMsg(e.message, "err"); $("#dep-amount").focus(); return; }
    const memo = String($("#dep-memo").value || "").slice(0, 64);
    setMsg("Signing and sending. This takes a few seconds...");
    try {
      await busy(btn, async () => {
        const A = CR.A;
        const r = await CR.invoke(keys.family, inst.contractId, "deposit", [
          A.addr(keys.family.pub), A.addr(keys.facility.pub), A.str(RES_ID), A.i128(stroops), A.str(memo),
        ]);
        const id = r.value !== null && r.value !== undefined ? String(r.value) : "?";
        rememberTx(id, "deposit", r.hash);
        log("Family deposited " + fmt(stroops) + " XLM (deposit #" + id + "). Funds are held in escrow.", { tx: r.hash, kind: "ok" });
        setMsg("Sent. Deposit #" + id + " is waiting for the facility.", "ok");
      });
      await refresh();
      setTimeout(() => refresh(), 5000);
    } catch (e) {
      const t = errText(e);
      setMsg("Not sent: " + t, "err");
      log("Deposit failed: " + t, { kind: "err" });
    }
  }

  async function doReclaim(id, btn, errEl) {
    errEl.textContent = "";
    try {
      await busy(btn, async () => {
        const r = await CR.invoke(keys.family, inst.contractId, "reclaim", [CR.A.addr(keys.family.pub), CR.A.u64(id)]);
        rememberTx(id, "reclaim", r.hash);
        log("Family reclaimed deposit #" + id + ". Full amount refunded.", { tx: r.hash, kind: "ok" });
      });
      delete depCache[String(id)];
      await refresh();
      setTimeout(() => refresh(), 5000);
    } catch (e) {
      const t = errText(e);
      errEl.textContent = t;
      log("Reclaim of #" + id + " failed: " + t, { kind: "err" });
    }
  }

  async function doCredit(id, btn, others, errEl) {
    errEl.textContent = "";
    others.forEach((b) => (b.disabled = true));
    try {
      await busy(btn, async () => {
        const r = await CR.invoke(keys.facility, inst.contractId, "credit", [CR.A.addr(keys.facility.pub), CR.A.u64(id)]);
        rememberTx(id, "credit", r.hash);
        log("Facility credited deposit #" + id + " to the commissary. Net paid to settlement.", { tx: r.hash, kind: "ok" });
      });
      await refresh();
      setTimeout(() => refresh(), 5000);
    } catch (e) {
      const t = errText(e);
      errEl.textContent = t;
      log("Credit of #" + id + " failed: " + t, { kind: "err" });
    } finally { others.forEach((b) => (b.disabled = false)); }
  }

  async function doReject(id, reason, btn, others, errEl) {
    errEl.textContent = "";
    const why = String(reason || "").trim().slice(0, 64) || "Rejected by facility";
    others.forEach((b) => (b.disabled = true));
    try {
      await busy(btn, async () => {
        const r = await CR.invoke(keys.facility, inst.contractId, "reject", [CR.A.addr(keys.facility.pub), CR.A.u64(id), CR.A.str(why)]);
        rememberTx(id, "reject", r.hash);
        log("Facility rejected deposit #" + id + " (" + why + "). Full refund to the family.", { tx: r.hash, kind: "ok" });
      });
      await refresh();
      setTimeout(() => refresh(), 5000);
    } catch (e) {
      const t = errText(e);
      errEl.textContent = t;
      log("Reject of #" + id + " failed: " + t, { kind: "err" });
    } finally { others.forEach((b) => (b.disabled = false)); }
  }

  // Keep the reclaim countdown honest without re-reading every deposit.
  async function tickLedger() {
    if (!CR || !inst || !keys || document.hidden || $("#roles").hidden) return;
    try {
      const led = await CR.rpc.getLatestLedger();
      latestLedger = led.sequence;
      renderFamilyDeposits();
    } catch (e) { /* ignore; next tick will try again */ }
  }

  // ---------- boot ----------
  function initDemo() {
    const startBtn = $("#btn-start");
    const loadErr = window.CR_LOAD_ERROR || (!CR ? "The Stellar SDK did not load, so the live demo is unavailable." : null);
    if (loadErr) {
      const n = $("#demo-loaderror");
      n.textContent = loadErr + " The fee calculator still works.";
      n.hidden = false;
      startBtn.disabled = true;
      $("#btn-reset").disabled = true;
      return;
    }
    if (!CFG.CANONICAL || !CFG.CANONICAL.wasmHash) {
      $("#demo-unconfigured").hidden = false;
      startBtn.disabled = true;
    }

    startBtn.addEventListener("click", startDemo);
    $("#btn-reset").addEventListener("click", resetDemo);
    $("#btn-refresh").addEventListener("click", () => refresh());
    $("#deposit-form").addEventListener("submit", doSend);
    $("#btn-quote").addEventListener("click", (e) => doQuote(e.currentTarget));
    let qt = null;
    $("#dep-amount").addEventListener("input", () => {
      clearTimeout(qt);
      qt = setTimeout(() => { if (inst) doQuote(null); }, 700);
    });

    // Resume a demo from an earlier visit.
    keys = CR.loadKeys(NS);
    inst = loadJSON(INST_KEY);
    txmap = loadJSON(TX_KEY) || {};
    if (keys && inst && inst.contractId) {
      renderAccounts(null);
      showRoles();
      log("Resumed your demo from this browser.", { contract: inst.contractId });
      refresh().then(() => doQuote(null));
    } else if (keys) {
      renderAccounts(null);
    }
    updateControls();
    setInterval(tickLedger, 20000);
  }

  initFeeCalc();
  initReference();
  initDemo();
})();
