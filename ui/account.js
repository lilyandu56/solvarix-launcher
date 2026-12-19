// Panneau de compte coulissant (port de solvarix_account.py) : avatar, état, temps de jeu / instances qui montent en compteur,
// connexion / changement de compte Microsoft, déconnexion avec confirmation, mode hors-ligne avec pseudo, raccourcis.
(() => {
  const SX = window.Solvarix;
  const { $, call, toast } = SX;
  const css = document.createElement("style");
  css.textContent = `
  #accScrim { position: fixed; inset: 0; z-index: 900; background: rgba(0,0,0,.6); opacity: 0; pointer-events: none; transition: opacity .25s; }
  #accScrim.on { opacity: 1; pointer-events: auto; }
  #accPanel { position: fixed; z-index: 901; left: calc(8px + env(safe-area-inset-left, 0px)); bottom: calc(8px + env(safe-area-inset-bottom, 0px));
    width: min(330px, calc(100vw - 16px)); max-height: calc(100dvh - 16px - env(safe-area-inset-top, 0px) - env(safe-area-inset-bottom, 0px)); overflow-y: auto; overflow-x: hidden;
    background: #232324; border: 1px solid #3a3a3c; border-top: 3px solid var(--accent); color: #e8e8e8; padding: 16px; box-sizing: border-box;
    display: flex; flex-direction: column; gap: 10px; opacity: 0; visibility: hidden; transform: translateY(14px) scaleY(.96); transform-origin: bottom left;
    transition: opacity .24s, transform .3s cubic-bezier(.2,.8,.2,1), visibility 0s .3s; }
  #accPanel.on { opacity: 1; visibility: visible; transform: none; transition: opacity .24s, transform .38s cubic-bezier(.2,.8,.2,1), visibility 0s; }
  #accPanel > * { flex: none; }
  #accPanel.on > .prow { animation: accIn .36s cubic-bezier(.2,1.2,.4,1) both; animation-delay: calc(var(--i, 0) * 55ms + 100ms); }
  @keyframes accIn { from { opacity: 0; transform: translateX(-24px); } to { opacity: 1; transform: none; } }
  .phead { display: flex; align-items: center; gap: 14px; min-width: 0; }
  .pring { width: 78px; height: 78px; flex: none; display: grid; place-items: center; border: 3px solid #4a4a4c; padding: 4px; box-sizing: border-box; }
  .pring.act { border-color: var(--accent); }
  
  .pring > * { width: 100%; height: 100%; display: grid; place-items: center; font-size: 28px; font-weight: 800; background: #333; image-rendering: pixelated; }
  .pring canvas { image-rendering: pixelated; }
  .pcol { min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .pname { font-size: 19px; font-weight: 700; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ppill { align-self: flex-start; font-size: 10px; font-weight: 700; padding: 2px 8px; background: var(--accent); color: var(--on); }
  .ppill.off { background: #4a4a4c; color: #d0d0d0; }
  .psub { color: #8a8a8c; font-size: 11px; }
  .psec { color: #8a8a8c; font-size: 10px; font-weight: 700; padding-top: 4px; letter-spacing: .04em; }
  .pstats { display: flex; gap: 8px; }
  .pstat { flex: 1; min-width: 0; background: #262627; border: 1px solid #333; padding: 8px 12px; }
  .pstat b { display: block; color: var(--accent); font-size: 18px; font-weight: 700; }
  #accPanel button.pbtn { width: 100%; min-height: 40px; border-radius: 0; text-align: left; padding: 8px 14px; background: #2c2c2e; color: #e8e8e8; border: 0; border-bottom: 1px solid #3a3a3c;
    font-weight: 500; position: relative; overflow: hidden; transition: padding-left .2s, color .2s, background .2s; cursor: pointer; }
  #accPanel button.pbtn:hover { padding-left: 20px; color: var(--accent2); background: #2c2c2e; box-shadow: inset 3px 0 0 var(--accent); }
  #accPanel button.pbtn.danger:hover { color: #ff8080; box-shadow: inset 3px 0 0 #e06060; }
  #accPanel button.pbtn.acc { min-height: 44px; text-align: center; background: #d6d0cf; color: #1b1b1b; font-weight: 700; border-bottom: 4px solid #8a8584; padding-left: 14px; box-shadow: none; }
  #accPanel button.pbtn.acc:hover { background: #f4f0ef; padding-left: 14px; box-shadow: none; color: #1b1b1b; }
  .ptog { display: flex; align-items: center; gap: 10px; min-height: 38px; }
  .ptog span { flex: 1; font-size: 13px; }
  .sw { width: 46px; height: 24px; flex: none; border-radius: 0; background: #3a3a3c; position: relative; cursor: pointer; transition: background .22s; border: 0; padding: 0; }
  .sw::after { content: ""; position: absolute; top: 3px; left: 3px; width: 18px; height: 18px; border-radius: 50%; background: #f4f0ef; transition: transform .25s cubic-bezier(.2,1.6,.4,1); }
  .sw.on { background: var(--accent); } .sw.on::after { transform: translateX(22px); }
  .pcollapse { display: grid; grid-template-rows: 0fr; transition: grid-template-rows .26s cubic-bezier(.2,.8,.2,1); }
  .pcollapse.on { grid-template-rows: 1fr; } .pcollapse > div { overflow: hidden; display: flex; flex-direction: column; gap: 8px; padding-top: 2px; }
  .pcollapse input { background: #1a1a1b; border: 1px solid #3a3a3c; padding: 8px; border-radius: 0; color: #e8e8e8; min-height: 38px; box-sizing: border-box; width: 100%; }
  .pcollapse input:focus { border-color: var(--accent); outline: none; }
  .pflash { height: 16px; font-size: 11px; color: #6fd16f; transition: opacity .3s; } .pflash.bad { color: #e0a060; }
  .shake { animation: accShake .43s; } @keyframes accShake { 20% { transform: translateX(-9px); } 40% { transform: translateX(8px); } 60% { transform: translateX(-5px); } 80% { transform: translateX(3px); } }
  #acct.open .chev { transform: rotate(180deg); color: var(--accent); } #acct .chev { transition: transform .3s; }
  @media (prefers-reduced-motion: reduce) { #accPanel, #accPanel * { animation: none !important; transition: none !important; } }`;
  document.head.append(css);

  const scrim = Object.assign(document.createElement("div"), { id: "accScrim" });
  const panel = Object.assign(document.createElement("div"), { id: "accPanel" });
  panel.setAttribute("role", "dialog"); panel.setAttribute("aria-label", "Compte");
  panel.innerHTML = `
    <div class="prow phead"><div class="pring" id="pRing"><span id="pAv">?</span></div>
      <div class="pcol"><div class="pname" id="pName"></div><span class="ppill" id="pPill"></span><div class="psub" id="pSub"></div></div></div>
    <div class="prow pstats"><div class="pstat"><b id="pTime">0 h 00</b><span class="psub">Temps de jeu</span></div><div class="pstat"><b id="pInst">0</b><span class="psub">Instances</span></div></div>
    <div class="prow psec">COMPTE</div>
    <button class="prow pbtn acc" id="pMs"></button>
    <button class="prow pbtn danger" id="pOut">⏻  Se déconnecter</button>
    <div class="prow psec">MODE HORS-LIGNE</div>
    <div class="prow ptog" id="pOffRow"><span>Jouer hors-ligne</span><button class="sw" id="pTog" role="switch" aria-label="Jouer hors-ligne"></button></div>
    <div class="prow pcollapse" id="pCol"><div><input id="pNick" maxlength="16" placeholder="Pseudo hors-ligne" autocomplete="off"><button class="pbtn" id="pSave">✔  Enregistrer le pseudo</button></div></div>
    <div class="pflash" id="pFlash"></div>
    <div class="prow psec">RACCOURCIS</div>
    <button class="prow pbtn" id="pSkin">Mon skin</button>
    <button class="prow pbtn" id="pSet">Paramètres du compte</button>`;
  document.body.append(scrim, panel);
  [...panel.querySelectorAll(".prow")].forEach((r, i) => r.style.setProperty("--i", i));
  const P = (id) => panel.querySelector("#" + id);

  let open = false, confirm = false, confirmT = 0, flashT = 0;
  const acct = () => SX.S.cfg?.account || {};
  const fmtTime = (s) => `${Math.floor(s / 3600)} h ${String(Math.floor(s % 3600 / 60)).padStart(2, "0")}`;

  function count(el, to, fmt, delay) {
    const t0 = performance.now() + delay;
    const tick = (now) => {
      const k = Math.max(0, Math.min(1, (now - t0) / 950)), e = 1 - Math.pow(1 - k, 3);
      el.textContent = fmt(Math.round(to * e));
      if (k < 1 && open) requestAnimationFrame(tick);
    };
    el.textContent = fmt(0); requestAnimationFrame(tick);
  }

  function refresh(full = true) {
    const a = acct(), modeMs = a.mode === "microsoft", ms = modeMs && !!a.refresh;
    const name = (modeMs ? a.username : a.offline_name) || "Joueur";
    P("pName").textContent = name; P("pSub").textContent = modeMs ? "Compte Microsoft" : "Hors-ligne";
    const pill = P("pPill"); pill.textContent = ms ? "CONNECTÉ" : "HORS-LIGNE"; pill.classList.toggle("off", !ms);
    P("pRing").classList.toggle("act", ms);
    const src = $("#avatar"), av = P("pAv"); av.textContent = "";
    const cv = src?.querySelector("canvas");
    if (cv) { const c = document.createElement("canvas"); c.width = cv.width; c.height = cv.height; c.getContext("2d").drawImage(cv, 0, 0); av.append(c); }
    else av.textContent = (name || "?")[0].toUpperCase();
    P("pMs").textContent = ms ? "⇄  Changer de compte Microsoft" : "Se connecter avec Microsoft";
    P("pOut").style.display = ms ? "" : "none"; resetOut();
    const ins = SX.S.cfg?.instances || [];
    P("pTime").textContent = fmtTime(ins.reduce((n, i) => n + (+i.playtime || 0), 0)); P("pInst").textContent = ins.length;
    if (full) { P("pTog").classList.toggle("on", !modeMs); P("pCol").classList.toggle("on", !modeMs); P("pNick").value = a.offline_name || "Player"; }
  }
  function resetOut() { confirm = false; clearTimeout(confirmT); P("pOut").textContent = "⏻  Se déconnecter"; }
  function flash(text, ok = true) {
    const f = P("pFlash"); clearTimeout(flashT); f.textContent = text; f.classList.toggle("bad", !ok); f.style.opacity = 1;
    flashT = setTimeout(() => { f.style.opacity = 0; flashT = setTimeout(() => { f.textContent = ""; }, 300); }, 2300);
  }
  const reload = async () => { await SX.loadState(); refresh(false); };

  function openPanel() {
    if (open) return; open = true; refresh(true);
    const r = $("#acct")?.getBoundingClientRect(), w = Math.min(330, innerWidth - 16);
    if (r) panel.style.left = Math.max(8, Math.min(r.right + 10, innerWidth - w - 8)) + "px";
    scrim.classList.add("on"); panel.classList.remove("on"); void panel.offsetWidth; panel.classList.add("on"); $("#acct")?.classList.add("open");
    const ins = SX.S.cfg?.instances || [];
    count(P("pTime"), ins.reduce((n, i) => n + (+i.playtime || 0), 0), fmtTime, 350); count(P("pInst"), ins.length, String, 450);
  }
  function closePanel() { if (!open) return; open = false; scrim.classList.remove("on"); panel.classList.remove("on"); $("#acct")?.classList.remove("open"); resetOut(); }
  const toggle = () => (open ? closePanel() : openPanel());
  const settings = (sub) => { document.querySelector("main").dataset.sub = sub; SX.goto("settings"); };

  P("pMs").onclick = () => { closePanel(); setTimeout(() => { settings("accounts"); $("#msLogin").click(); }, 260); };
  P("pOut").onclick = async () => {
    if (!confirm) { confirm = true; P("pOut").textContent = "⏻  Clique pour confirmer"; confirmT = setTimeout(resetOut, 3000); return; }
    try { await call("logout"); await reload(); P("pTog").classList.add("on"); P("pCol").classList.add("on"); flash("Déconnecté du compte Microsoft."); }
    catch (e) { flash(String(e), false); }
  };
  P("pTog").onclick = async () => {
    const on = !P("pTog").classList.contains("on"), a = acct();
    if (!on && !a.refresh) { const r = P("pOffRow"); r.classList.remove("shake"); void r.offsetWidth; r.classList.add("shake"); flash("Connecte-toi d'abord avec Microsoft.", false); return; }
    P("pTog").classList.toggle("on", on); P("pCol").classList.toggle("on", on);
    try { await call("set_offline", { name: P("pNick").value || a.offline_name || "Player", offline: on }); await reload(); }
    catch (e) { flash(String(e), false); }
  };
  const save = async () => {
    try { await call("set_offline", { name: P("pNick").value.trim() || "Player", offline: true }); await reload(); flash("Pseudo enregistré."); }
    catch (e) { flash(String(e), false); }
  };
  P("pSave").onclick = save; P("pNick").addEventListener("keydown", (e) => { if (e.key === "Enter") save(); });
  P("pSkin").onclick = () => { closePanel(); setTimeout(() => SX.goto("skins"), 230); };
  P("pSet").onclick = () => { closePanel(); setTimeout(() => settings("accounts"), 230); };
  scrim.onclick = closePanel;
  document.addEventListener("keydown", (e) => { if (e.key === "Escape" && open) { e.stopPropagation(); closePanel(); } }, true);

  window.AccountPanel = { open: openPanel, close: closePanel, toggle };
})();
