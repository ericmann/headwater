// Headwater walkthrough. No dependencies; the lane demo uses WebCrypto (P-256 and SHA-256).
(() => {
  "use strict";
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];

  // ── scroll scenes: mark each scene with at-N for every step reached ──
  const desktop = window.matchMedia("(min-width: 900px)");
  let stepObserver;
  function watchSteps() {
    if (stepObserver) stepObserver.disconnect();
    // The trigger line sits mid-screen on desktop and below the pinned stage on small screens.
    const margin = desktop.matches ? "-50% 0px -50% 0px" : "-72% 0px -28% 0px";
    stepObserver = new IntersectionObserver((entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        const scene = e.target.closest(".scene");
        const n = Number(e.target.dataset.step);
        const total = $$(".step", scene).length;
        for (let i = 1; i <= total; i++) scene.classList.toggle(`at-${i}`, i <= n);
        $$(".step", scene).forEach((s) => s.classList.toggle("is-active", s === e.target));
      }
    }, { rootMargin: margin, threshold: 0 });
    $$(".step").forEach((s) => stepObserver.observe(s));
  }
  $$(".scene").forEach((s) => { s.classList.add("at-1"); $(".step", s).classList.add("is-active"); });
  watchSteps();
  desktop.addEventListener("change", watchSteps);

  // ── chapter rail ──
  const chapters = $$("[data-chapter]");
  const railLinks = new Map($$(".rail a").map((a) => [a.getAttribute("href").slice(1), a]));
  const railFill = $("#railFill");
  const night = $(".night");
  function onScroll() {
    const max = document.documentElement.scrollHeight - window.innerHeight;
    if (railFill) railFill.style.height = `${Math.min(100, (window.scrollY / max) * 100)}%`;
    const mid = window.innerHeight / 2;
    let current = null;
    for (const c of chapters) if (c.getBoundingClientRect().top <= mid) current = c.id;
    railLinks.forEach((a, id) => a.setAttribute("aria-current", String(id === current)));
    const nr = night.getBoundingClientRect();
    document.body.classList.toggle("in-night", nr.top <= mid && nr.bottom >= mid);
  }
  window.addEventListener("scroll", onScroll, { passive: true });
  window.addEventListener("resize", onScroll);
  onScroll();

  // ── cast ──
  const CAST = {
    party: {
      name: "A party",
      what: "An identity, such as Ana. A party is a key, and software acts for it.",
      holds: "One root key, quantum-safe. It is the identity.",
      signs: "Her registration, each new lane, and each lane she withdraws. Rarely.",
      breaks: "She can do what her own contracts allow and nothing else. She cannot move anyone else's assets.",
    },
    participant: {
      name: "Her participant",
      what: "The software that works for Ana. It keeps her keys, signs for her, submits to the ordering service and replays every batch.",
      holds: "Ana's root key and the seeds for her small single-use keys, on its own disk.",
      signs: "Day-to-day payments with single-use keys. Root signatures only when a lane is opened or withdrawn.",
      breaks: "It can sign anything for the parties whose keys it holds. It cannot make the ledger accept what the rules reject.",
    },
    ordering: {
      name: "The ordering service",
      what: "The one process that puts submissions in order and gives each a record time. In this build there is exactly one.",
      holds: "A quantum-safe signing key of its own, and the keys that open sealed submissions.",
      signs: "One signature per batch, covering every entry in it.",
      breaks: "It can delay or refuse submissions. It can also read a submission before ordering it, which is the gap shown further down. It cannot fake an outcome unnoticed, because everyone replays its batches.",
    },
    others: {
      name: "Everyone else's participants",
      what: "The same software, working for Ben, Cy and the rest.",
      holds: "Their own parties' keys, and the ordering service's public key.",
      signs: "Their own parties' payments.",
      breaks: "Nothing of Ana's. Each one replays every batch and stops with a logged reason if its result differs.",
    },
    governance: {
      name: "Governance members",
      what: "Three key holders named when the ledger is created. Their only job is to schedule the quantum day.",
      holds: "One quantum-safe key each.",
      signs: "A date for the switch-over, and nothing else.",
      breaks: "One alone can do nothing. Two together can set the date, after a minimum notice period. They cannot change any contract.",
    },
    verifier: {
      name: "An evidence verifier",
      what: "Anyone, at any later time, checking that one entry really was recorded.",
      holds: "The ordering service's public key. Nothing more.",
      signs: "Nothing.",
      breaks: "Given the wrong public key it would accept evidence the real service never signed. Given the right one, a single flipped bit makes the check fail.",
    },
    attacker: {
      name: "The attacker",
      what: "A stand-in for someone with a quantum computer. It sees what is public and, a short time after seeing a classical public key, holds the matching private key.",
      holds: "Private keys for classical public keys it has already seen. Never a root key.",
      signs: "Forged payments, forged lanes and forged evidence, with recovered classical keys only.",
      breaks: "It is the thing being defended against. What it manages, and what it does not, is the second half of this page.",
    },
  };
  const castPanel = $("#castPanel");
  function showActor(id) {
    const a = CAST[id];
    castPanel.innerHTML = `<h3>${a.name}</h3><p>${a.what}</p><dl><dt>Holds</dt><dd>${a.holds}</dd><dt>Signs</dt><dd>${a.signs}</dd><dt>If dishonest</dt><dd>${a.breaks}</dd></dl>`;
    $$(".cast-list button").forEach((b) => b.setAttribute("aria-selected", String(b.dataset.actor === id)));
  }
  $$(".cast-list button").forEach((b) => b.addEventListener("click", () => showActor(b.dataset.actor)));
  showActor("party");

  // ── crypto helpers ──
  const enc = new TextEncoder();
  const hex = (u8) => [...u8].map((b) => b.toString(16).padStart(2, "0")).join("");
  const short = (u8) => { const h = hex(u8); return `${h.slice(0, 8)}…${h.slice(-4)}`; };
  const sha = async (u8) => new Uint8Array(await crypto.subtle.digest("SHA-256", u8));
  const cat = (...parts) => { const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0)); let o = 0; for (const p of parts) { out.set(p, o); o += p.length; } return out; };
  const same = (a, b) => a.length === b.length && a.every((v, i) => v === b[i]);
  const EC = { name: "ECDSA", namedCurve: "P-256" };
  const SIG = { name: "ECDSA", hash: "SHA-256" };
  async function newKey() {
    const kp = await crypto.subtle.generateKey(EC, true, ["sign", "verify"]);
    const pk = new Uint8Array(await crypto.subtle.exportKey("raw", kp.publicKey));
    return { kp, pk, commit: await sha(pk) };
  }
  async function sign(key, msg, next) {
    return new Uint8Array(await crypto.subtle.sign(SIG, key.kp.privateKey, cat(enc.encode(msg), next)));
  }

  // Merkle tree with the protocol's shape: an odd node is promoted unchanged.
  async function merkleRoot(leaves) {
    let level = leaves;
    while (level.length > 1) {
      const up = [];
      for (let i = 0; i < level.length; i += 2) up.push(i + 1 < level.length ? await sha(cat(level[i], level[i + 1])) : level[i]);
      level = up;
    }
    return level[0];
  }

  // ── the lane and its tiny ledger ──
  const USES = 6;
  const lab = { keys: [], open: null, uses: 0, entries: [], busy: false };
  const drawer = $("#drawer"), log = $("#log"), payBtn = $("#payBtn");
  const PAYEES = ["Ben 10", "Cy 4", "Ben 25", "Dee 7", "Cy 12", "Ben 3"];

  // The ledger's decision. Order matters: the fingerprint is checked before the signature.
  async function apply(sub) {
    if (!same(await sha(sub.pk), lab.open)) return { code: "E_COMMITMENT_MISMATCH", ok: false };
    const pub = await crypto.subtle.importKey("raw", sub.pk, EC, false, ["verify"]);
    const good = await crypto.subtle.verify(SIG, pub, sub.sig, cat(enc.encode(sub.msg), sub.next));
    if (!good) return { code: "bad signature", ok: false };
    lab.open = sub.next; lab.uses += 1;
    return { code: "Accepted", ok: true };
  }

  function renderLab() {
    drawer.innerHTML = lab.keys.slice(0, USES).map((k, i) => {
      const state = i < lab.uses ? "spent" : i === lab.uses ? "next" : "secret";
      const word = state === "spent" ? "spent, public" : state === "next" ? "next, secret" : "secret";
      return `<li class="${state}"><span>Key ${i + 1}</span><span class="kh">${state === "spent" ? hex(k.pk).slice(2, 10) : "••••••••"}</span><span>${word}</span></li>`;
    }).join("");
    $("#openCommit").textContent = lab.uses >= USES ? "lane used up" : short(lab.open);
    $("#uses").textContent = `${lab.uses} of ${USES}`;
    payBtn.disabled = lab.uses >= USES || lab.busy;
    payBtn.textContent = lab.uses >= USES ? "This lane is used up" : "Pay with the next key";
  }
  function addLog(msg, res, why, attacker) {
    $(".empty", log)?.remove();
    const li = document.createElement("li");
    if (attacker) li.className = "from-attacker";
    li.innerHTML = `<span class="code ${res.ok ? "ok" : "bad"}">${res.code}</span><span>${msg}</span><span class="why">${why}</span>`;
    log.prepend(li);
  }
  async function resetLab() {
    lab.busy = true; payBtn.disabled = true;
    lab.keys = await Promise.all(Array.from({ length: USES + 1 }, newKey));
    lab.open = lab.keys[0].commit; lab.uses = 0; lab.entries = [];
    log.innerHTML = '<li class="empty">Nothing recorded yet. Make a payment.</li>';
    lab.busy = false; renderLab();
  }
  async function pay() {
    if (lab.busy || lab.uses >= USES) return;
    lab.busy = true;
    const i = lab.uses, key = lab.keys[i], next = lab.keys[i + 1].commit;
    const msg = `Ana pays ${PAYEES[i % PAYEES.length]}`;
    const sub = { pk: key.pk, sig: await sign(key, msg, next), next, msg };
    const expected = short(lab.open);
    const res = await apply(sub);
    if (res.ok) lab.entries.push(await sha(cat(enc.encode(msg), sub.pk)));
    addLog(msg, res, `Key ${i + 1} hashes to ${expected}, the signature verifies, and the lane now expects ${short(next)}.`);
    lab.busy = false; renderLab();
  }
  payBtn.addEventListener("click", pay);
  $("#resetBtn").addEventListener("click", resetLab);

  // ── evidence ──
  const EV_OTHERS = ["Ben pays Cy 4", "Cy pays Ana 1", "Ana pays Cy 6"];
  const EV_ORIGINAL = "Ana pays Ben 10";
  let evSigned = null, evSiblings = null;
  async function evidenceInit() {
    evSiblings = await Promise.all(EV_OTHERS.map((t) => sha(enc.encode(t))));
    evSigned = await merkleRoot([await sha(enc.encode(EV_ORIGINAL)), ...evSiblings]);
    $("#evSigned").textContent = short(evSigned);
    evidenceCheck();
  }
  async function evidenceCheck() {
    const leaf = await sha(enc.encode($("#evEntry").value));
    const root = await merkleRoot([leaf, ...evSiblings]);
    $("#evLeaf").textContent = short(leaf);
    $("#evRoot").textContent = short(root);
    const v = $("#evVerdict"), ok = same(root, evSigned);
    v.className = `verdict ${ok ? "ok" : "bad"}`;
    v.textContent = ok ? "The hashes lead to the signed root. This entry was recorded." : "The hashes do not lead to the signed root. This is not what was recorded.";
  }
  $("#evEntry").addEventListener("input", evidenceCheck);

  // ── attacker ──
  const out = $("#attackOut");
  const show = (title, rows, verdict, code, sim) => {
    out.innerHTML = `<h3>${title}</h3><dl>${rows.map(([k, v, m]) => `<dt>${k}</dt><dd${m ? ' class="mono"' : ""}>${v}</dd>`).join("")}</dl><p><span class="code bad">${code}</span></p><p>${verdict}</p>${sim ? `<p class="sim">${sim}</p>` : ""}`;
  };
  async function attack(kind) {
    if (lab.busy) return;
    if (lab.uses === 0) await pay();           // the attacker needs a spent key to start from
    const i = lab.uses - 1, stolen = lab.keys[i];
    const mine = await newKey();
    const msg = "Ana pays Mal 900";
    if (kind === "reuse" || kind === "backdate") {
      if (lab.uses >= USES) { show("The lane is used up", [], "Every key in this lane is spent, so there is nothing left for it to expect. Open a fresh lane above and try again.", "lane used up"); return; }
      const sub = { pk: stolen.pk, sig: await sign(stolen, msg, mine.commit), next: mine.commit, msg };
      const expects = short(lab.open);
      const res = await apply(sub);
      addLog(msg, res, kind === "reuse" ? `Signed with spent key ${i + 1}.` : `Signed with spent key ${i + 1}, claiming an earlier time.`, true);
      renderLab();
      if (kind === "reuse") {
        show("Reusing the spent key", [
          [`Hash of the key presented (key ${i + 1})`, short(await sha(stolen.pk)), true],
          ["Hash the lane expects now", expects, true],
        ], "The signature is genuine: the attacker really does hold the private key. It does not matter. The lane moved on when Ana spent that key, so the ledger stops at the first check and never looks at the signature. The lane is unchanged.", res.code);
      } else {
        show("Claiming an earlier time", [
          ["Time the forged payment claims", "three seconds before Ana's payment"],
          ["Time the ledger uses", "the ordering service's record time, now"],
          ["Hash the lane expects now", expects, true],
        ], "Nothing a submitter says about time is consulted. The forgery is judged at the moment it is recorded, and by then the lane expects a different key.", res.code);
      }
    } else if (kind === "delegation") {
      show("Opening a new lane in Ana's name", [
        ["A new lane must be signed by", "Ana's root key, which is quantum-safe"],
        ["The attacker signed with", `spent classical key ${i + 1}`],
      ], "The attacker's method only breaks classical keys. Ana's root key is quantum-safe, so it cannot be recovered, and a classical signature in its place does not verify.", "E_BAD_ROOT_SIGNATURE", "The root-key check is described here, not run: browsers have no quantum-safe signatures built in yet.");
    } else {
      const forged = await sha(cat(enc.encode(msg), stolen.pk));
      const signedRoot = await merkleRoot(lab.entries);
      const claimed = await merkleRoot([...lab.entries.slice(0, -1), forged]);
      show("Presenting a forged entry as old evidence", [
        ["Root the ordering service signed for this batch", short(signedRoot), true],
        ["Root the forged bundle leads to", short(claimed), true],
      ], "The forged payment carries a valid classical signature, and that is no help. Evidence is checked against the ordering service's quantum-safe signature over the batch, and that signature never covered this entry.", "not in the signed batch", "The two roots are computed in your browser from the payments in the lane above.");
    }
  }
  $$("[data-attack]").forEach((b) => b.addEventListener("click", () => attack(b.dataset.attack)));

  // ── sealing ──
  const sealToggle = $("#sealToggle"), tap = $("#tapView");
  function renderTap() {
    const k = lab.keys[Math.min(lab.uses, USES - 1)];
    if (sealToggle.checked) {
      const noise = hex(crypto.getRandomValues(new Uint8Array(96))).replace(/(.{32})/g, "$1\n").trim();
      tap.textContent = `What the tap sees:\n${noise}\nKeys seen early: 0`;
    } else {
      tap.innerHTML = `What the tap sees:\n  payment: Ana pays Ben 10\n  key:     <span class="seen">${k ? hex(k.pk).slice(0, 48) : ""}…</span>\n  signature, next fingerprint\n<span class="seen">Keys seen early: 1</span>\nThe forgery still loses if Ana's payment is ordered first.`;
    }
    sealToggle.nextElementSibling.textContent = sealToggle.checked ? "Sealing on" : "Sealing off";
  }
  sealToggle.addEventListener("change", renderTap);

  // ── the ordering race ──
  const BATCH_MS = 50, SCALE_MS = 300;                // batch.interval_ms default; slider range
  const tau = $("#tau");
  function renderRace() {
    const t = Number(tau.value);
    $("#tauOut").textContent = `${t} ms`;
    $("#raceTau").style.left = $("#raceLt").style.left = `${(t / SCALE_MS) * 100}%`;
    const v = $("#raceVerdict");
    if (t < BATCH_MS) {
      v.className = "verdict bad";
      v.innerHTML = `The forgery is ready before the batch closes and goes in first. Forged payment: <span class="code ok">Accepted</span> Ana's payment: <span class="code bad">E_COMMITMENT_MISMATCH</span>`;
    } else {
      v.className = "verdict ok";
      v.innerHTML = `The batch closes before the key is recovered. Ana's payment: <span class="code ok">Accepted</span> Forged payment: <span class="code bad">E_COMMITMENT_MISMATCH</span>`;
    }
  }
  tau.addEventListener("input", renderRace);
  renderRace();

  // ── quantum day ──
  const members = $$("[data-member]"), qTime = $("#qTime"), timeline = $("#qTimeline");
  const cell = (id, ok, text) => { $(id).innerHTML = `<span class="code ${ok ? "ok" : "bad"}">${text}</span>`; };
  function renderQday() {
    const n = members.filter((m) => m.checked).length;
    const scheduled = n >= 2;
    const g = $("#govVerdict");
    if (n === 0) { g.className = "verdict"; g.textContent = "No date is set. Tick members to sign one."; }
    else if (!scheduled) { g.className = "verdict bad"; g.innerHTML = `One signature is below the threshold of two. <span class="code bad">E_GOVERNANCE</span>`; }
    else { g.className = "verdict ok"; g.innerHTML = `${n === 2 ? "Two" : "Three"} distinct members signed the same date. <span class="code ok">Accepted</span> Now drag record time across it.`; }
    qTime.disabled = !scheduled;
    timeline.classList.toggle("locked", !scheduled);
    const after = scheduled && Number(qTime.value) >= 50;
    cell("#qClassical", !after, after ? "E_QUANTUM_DAY" : "Accepted");
    cell("#qStatic", true, "Accepted");
    cell("#qNewLane", !after, after ? "E_QUANTUM_DAY" : "Accepted");
    $("#qState").textContent = after ? "digest 9f3a…e2, unchanged" : "digest 9f3a…e2";
  }
  members.forEach((m) => m.addEventListener("change", renderQday));
  qTime.addEventListener("input", renderQday);
  renderQday();

  // ── start ──
  if (window.crypto?.subtle) {
    resetLab().then(renderTap);
    evidenceInit();
  } else {
    $("#labRoot").insertAdjacentHTML("beforebegin", '<p class="verdict bad">The live demo needs a secure page (https or localhost) so your browser can make keys.</p>');
  }
})();
