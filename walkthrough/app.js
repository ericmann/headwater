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
      what: "A somebody: Ana, a bank, a company. On the ledger, Ana simply is her big key.",
      holds: "One big quantum-safe key. Think of the master password to a password manager.",
      signs: "Almost nothing. Joining, opening a lane, closing a lane.",
      breaks: "She can do what her own contracts let her do. She can't touch anyone else's money.",
    },
    participant: {
      name: "Her participant",
      what: "The software that works for Ana. It keeps her keys, signs for her, sends her payments in, and re-checks every batch that comes back.",
      holds: "Ana's big key and the seeds her small keys are made from, on its own disk.",
      signs: "Everyday payments, each with a fresh small key. It reaches for the big key only to open or close a lane.",
      breaks: "It can sign anything for the people whose keys it holds. It still can't get the ledger to accept something the rules turn away.",
    },
    ordering: {
      name: "The ordering service",
      what: "The post office. It puts payments in order and postmarks each with the time. This experiment has exactly one.",
      holds: "A big quantum-safe key of its own, and the keys that open sealed messages.",
      signs: "Each batch, once. That one signature covers every payment in it.",
      breaks: "It can stall you or ignore you. It can also peek at a payment before putting it in line, and that is the hole described further down. What it can't do is fake a result, because everybody re-checks its batches.",
    },
    others: {
      name: "Everyone else's participants",
      what: "The same software, working for Ben, Cy and the rest.",
      holds: "Their own people's keys, plus the ordering service's public key.",
      signs: "Their own people's payments.",
      breaks: "Nothing of Ana's. Each one re-runs every batch and stops, saying why, if it gets a different answer.",
    },
    governance: {
      name: "Governance members",
      what: "Three key holders named on the day the ledger is created. They have one job, which is to set the date the small keys retire.",
      holds: "One big quantum-safe key each.",
      signs: "A date. Nothing else.",
      breaks: "One alone can do nothing. Two together can set the date, with a minimum notice period. They can't alter a single contract.",
    },
    verifier: {
      name: "An evidence verifier",
      what: "Anybody, any number of years later, who wants to know whether a payment was really recorded.",
      holds: "The ordering service's public key. That's all.",
      signs: "Nothing.",
      breaks: "Hand it the wrong public key and it will believe a fake. Hand it the right one and changing a single bit of the record makes the check fail.",
    },
    attacker: {
      name: "The attacker",
      what: "Somebody with a quantum computer. It watches everything public, and a moment after it sees one of today's keys it has the private half.",
      holds: "Private keys for the small keys it has seen. Never a big key.",
      signs: "Forged payments, forged lanes and forged records, with stolen small keys.",
      breaks: "Breaking things is its job. The second half of this page is about how far it gets.",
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
    addLog(msg, res, `Key ${i + 1} matches ${expected}, the signature checks out, and the ledger is now waiting for ${short(next)}.`);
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
    v.textContent = ok ? "It connects. This payment is in the record." : "It doesn't connect. That is not what was recorded.";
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
      if (lab.uses >= USES) { show("The lane is used up", [], "Every key in this lane is spent, so the ledger isn't waiting for anything. Open a fresh lane above and try again.", "lane used up"); return; }
      const sub = { pk: stolen.pk, sig: await sign(stolen, msg, mine.commit), next: mine.commit, msg };
      const expects = short(lab.open);
      const res = await apply(sub);
      addLog(msg, res, kind === "reuse" ? `Signed with stolen key ${i + 1}.` : `Signed with stolen key ${i + 1}, with an earlier date written on it.`, true);
      renderLab();
      if (kind === "reuse") {
        show("Spending with the stolen key", [
          [`Fingerprint of the key the attacker presents (key ${i + 1})`, short(await sha(stolen.pk)), true],
          ["Fingerprint the ledger is waiting for", expects, true],
        ], "The signature is perfectly good. The attacker really has the key. And it makes no difference, because the ledger never gets as far as the signature. It asks the first question, does this key match the fingerprint on file, and the answer is no. Ana's payment already moved the lane along.", res.code);
      } else {
        show("Pretending it was signed earlier", [
          ["Date written on the forgery", "three seconds before Ana's payment"],
          ["Date the ledger goes by", "the ordering service's postmark, which says now"],
          ["Fingerprint the ledger is waiting for", expects, true],
        ], "You can write any date you like on a letter. The post office stamps it with today's. The ledger reads only the stamp, and by now it is waiting for a different key.", res.code);
      }
    } else if (kind === "delegation") {
      show("Opening a new lane as Ana", [
        ["A new lane has to be signed by", "Ana's big key"],
        ["What the attacker has", `her small key ${i + 1}`],
      ], "The quantum computer picks small locks. Ana's big key is a different kind of lock, built so that it can't, and a small key's signature is not accepted in its place.", "E_BAD_ROOT_SIGNATURE", "This one is described, not run. Browsers don't have quantum-safe signatures built in yet.");
    } else {
      const forged = await sha(cat(enc.encode(msg), stolen.pk));
      const signedRoot = await merkleRoot(lab.entries);
      const claimed = await merkleRoot([...lab.entries.slice(0, -1), forged]);
      show("Faking an old record", [
        ["What the ordering service signed for this batch", short(signedRoot), true],
        ["Where the forged record leads", short(claimed), true],
      ], "The forged payment has a genuine small signature on it. That proves nothing, since small signatures are exactly what we have stopped trusting. A record counts if it connects to the ordering service's big signature, and this one doesn't, because it was never in the batch.", "not in the signed batch", "Both fingerprints are computed in your browser from the payments in the lane above.");
    }
  }
  $$("[data-attack]").forEach((b) => b.addEventListener("click", () => attack(b.dataset.attack)));

  // ── sealing ──
  const sealToggle = $("#sealToggle"), tap = $("#tapView");
  function renderTap() {
    const k = lab.keys[Math.min(lab.uses, USES - 1)];
    if (sealToggle.checked) {
      const noise = hex(crypto.getRandomValues(new Uint8Array(96))).replace(/(.{32})/g, "$1\n").trim();
      tap.textContent = `What the eavesdropper gets:\n${noise}\nKeys seen early: 0`;
    } else {
      tap.innerHTML = `What the eavesdropper gets:\n  payment: Ana pays Ben 10\n  key:     <span class="seen">${k ? hex(k.pk).slice(0, 48) : ""}…</span>\n  signature, next fingerprint\n<span class="seen">Keys seen early: 1</span>\nEven so, the forgery loses unless it gets in line ahead of Ana.`;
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
      v.innerHTML = `The key is broken before the batch closes, and the forgery goes in first. Forged payment: <span class="code ok">Accepted</span> Ana's payment: <span class="code bad">E_COMMITMENT_MISMATCH</span>`;
    } else {
      v.className = "verdict ok";
      v.innerHTML = `The batch closes while the operator is still working on the key. Ana's payment: <span class="code ok">Accepted</span> Forged payment: <span class="code bad">E_COMMITMENT_MISMATCH</span>`;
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
    if (n === 0) { g.className = "verdict"; g.textContent = "Nobody has signed. Tick a member."; }
    else if (!scheduled) { g.className = "verdict bad"; g.innerHTML = `One signature isn't enough. It takes two. <span class="code bad">E_GOVERNANCE</span>`; }
    else { g.className = "verdict ok"; g.innerHTML = `${n === 2 ? "Two" : "Three"} members signed the same date, so the day is set. <span class="code ok">Accepted</span> Now drag time across it.`; }
    qTime.disabled = !scheduled;
    timeline.classList.toggle("locked", !scheduled);
    const after = scheduled && Number(qTime.value) >= 50;
    cell("#qClassical", !after, after ? "E_QUANTUM_DAY" : "Accepted");
    cell("#qStatic", true, "Accepted");
    cell("#qNewLane", !after, after ? "E_QUANTUM_DAY" : "Accepted");
    $("#qState").textContent = after ? "fingerprint 9f3a…e2, unchanged" : "fingerprint 9f3a…e2";
  }
  members.forEach((m) => m.addEventListener("change", renderQday));
  qTime.addEventListener("input", renderQday);
  renderQday();

  // ── start ──
  if (window.crypto?.subtle) {
    resetLab().then(renderTap);
    evidenceInit();
  } else {
    $("#labRoot").insertAdjacentHTML("beforebegin", '<p class="verdict bad">The live demo needs https (or localhost) before your browser will make keys.</p>');
  }
})();
