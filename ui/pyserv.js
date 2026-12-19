// Pages « comme la version Python » : Serveurs (3 onglets : Mes serveurs / Serveurs moddés / Héberger),
// Pour toi (recommandations automatiques) et ligne « Live » de la barre latérale.
(() => {
  const SX = window.Solvarix;
  const { registerPage, call, toast, esc, S, goto, loadState, listen } = SX;
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const fmtN = (n) => Number(n || 0).toLocaleString("fr-FR");
  const fmtDate = (t) => new Date(t * 1000).toLocaleString("fr-FR", { day: "2-digit", month: "2-digit", year: "numeric", hour: "2-digit", minute: "2-digit" }).replace(",", "");
  const empty = (m) => `<p class="muted">${esc(m)}</p>`;
  const safe = async (cmd, args) => { try { return await call(cmd, args || {}); } catch (e) { return null; } };

  const st = document.createElement("style");
  st.textContent = `
    .srv-tabs{display:flex!important;flex-direction:row!important;gap:6px;border-bottom:1px solid rgba(255,255,255,.1);margin:0 0 14px}
    .srv-tabs button{width:auto!important;background:none;border:0;border-bottom:2px solid transparent;color:#aaa;padding:8px 14px;cursor:pointer;font:inherit;box-shadow:none}
    .srv-tabs button.on{color:#a3e36a;border-bottom-color:#a3e36a}
    .srv-pane.hidden{display:none}
    #hostSel{width:auto!important;min-width:240px;flex:none!important}
    .srv-banner{display:block;width:100%;margin:10px 0;padding:10px}
    .srv-sugg{margin:8px 0;display:flex;gap:8px;align-items:center;flex-wrap:wrap}
    .srv-chips{display:flex;gap:8px;flex-wrap:wrap;margin:10px 0 16px}
    .srv-cap{text-transform:uppercase;margin:18px 0 8px}
    .srv-row{display:flex;gap:14px;align-items:center;justify-content:space-between;padding:12px 14px;margin:8px 0}
    .srv-row .tools{flex:none}
    .srv-row img{width:44px;height:44px;border-radius:0;flex:none}
    .srv-row .growc{flex:1;min-width:0}
    .srv-row p{margin:2px 0}
    .host-log{height:220px;overflow:auto;background:rgba(0,0,0,.35);padding:8px;font:12px/1.4 monospace;white-space:pre-wrap;margin:8px 0}
    .host-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(180px,1fr));gap:10px;margin:10px 0}
    .host-grid label{display:flex;flex-direction:column;gap:4px}
    .reco-cap{color:#a3e36a;margin:18px 0 8px}
    .reco-line{color:#a3e36a;margin:4px 0 12px}
    #recoForm.hidden{display:none}
  `;
  document.head.append(st);

  const instSelect = (sel) => {
    sel.innerHTML = "";
    for (const i of S.cfg.instances) sel.add(new Option(`${i.name} — ${i.mc_version}`, i.name));
    sel.value = S.cfg.last || S.cfg.instances[0]?.name || "";
  };
  const playOn = (name) => { $("#instSel").value = name; goto("home"); $("#playBtn").click(); };

  const servers = registerPage({
    id: "servers", label: "Serveurs", icon: "◎",
    html: `
      <div class="srv-tabs"><button data-t="mine" class="on">Mes serveurs</button><button data-t="mod">Serveurs moddés</button><button data-t="host">Héberger mon serveur</button></div>

      <div class="srv-pane" data-p="mine">
        <header><div><h2>Serveurs</h2><p class="muted">Tes serveurs, vérifiés en direct : joueurs connectés, latence, et connexion en un clic.</p></div></header>
        <button class="primary srv-banner" id="srvPal">Paladium · serveur moddé officiel</button>
        <form class="tools server-add" id="srvForm"><input id="serverAddr" placeholder="Adresse du serveur (ex : mc.hypixel.net)" maxlength="255" required><button class="primary">Ajouter</button><button type="button" id="serverRefresh">Actualiser ↻</button></form>
        <div class="srv-sugg muted">Suggestions : <button type="button" data-s="mc.hypixel.net">+ mc.hypixel.net</button><button type="button" data-s="play.cubecraft.net">+ play.cubecraft.net</button></div>
        <div class="cards row" id="serverList"></div>
      </div>

      <div class="srv-pane hidden" data-p="mod">
        <header><div><h2>Serveurs moddés</h2><p class="muted">Ajoute un serveur moddé sans connaître son IP : installe son pack, le launcher lit l'adresse dedans et se connecte tout seul.</p></div></header>
        <form class="tools" id="mpForm"><input id="mpQ" placeholder="Nom du serveur ou du pack (ex : Paladium, Faction, Create…)" style="flex:1"><button class="primary">Rechercher</button><button type="button" class="primary" id="mpImport">Importer un .mrpack</button></form>
        <div class="srv-chips"><button type="button" data-c="Paladium">Paladium</button><button type="button" data-c="Faction">Faction</button><button type="button" data-c="SkyBlock">SkyBlock</button><button type="button" data-c="RPG">RPG</button><button type="button" data-c="Create">Create</button><button type="button" data-c="Tech">Tech</button></div>
        <div id="mpResults"></div>
        <div id="mpInstalled"></div>
        <h3 class="srv-cap">Serveurs avec leur propre launcher</h3>
        <div id="palBox"></div>
      </div>

      <div class="srv-pane hidden" data-p="host">
        <header><div><h2>Héberger un serveur</h2><p class="muted">Crée un serveur Minecraft sur ton PC, lance-le en un clic et invite tes amis.</p></div></header>
        <div class="tools"><select id="hostSel"></select><button class="primary" id="hostNew">+ Nouveau serveur</button></div>
        <div id="hostCreate" class="glass panel hidden"></div>
        <div id="hostBody"></div>
      </div>`,
    onShow: () => { showMine(); },
  });

  function tab(t) {
    $$(".srv-tabs button", servers).forEach((b) => b.classList.toggle("on", b.dataset.t === t));
    $$(".srv-pane", servers).forEach((p) => p.classList.toggle("hidden", p.dataset.p !== t));
    if (t === "mine") showMine();
    if (t === "mod") { showPal(); showInstalledPacks(); }
    if (t === "host") showHost();
  }
  $$(".srv-tabs button", servers).forEach((b) => b.onclick = () => tab(b.dataset.t));

  async function showMine() {
    const list = $("#serverList", servers);
    list.innerHTML = empty("Chargement des serveurs…");
    const saved = (await safe("srv_list")) || [];
    if (!saved.length) { list.innerHTML = ""; return; }
    list.innerHTML = "";
    for (const server of saved) {
      const card = document.createElement("article");
      card.className = "glass panel server-card";
      card.innerHTML = `<div class="server-status muted">Vérification…</div><h3>${esc(server.name || server.addr)}</h3><p>${esc(server.addr)}</p><p class="muted" data-status>Vérification du serveur…</p><div class="tools"><select aria-label="Instance Minecraft"></select><button class="primary" data-action="play">Jouer</button><button data-action="add">Ajouter au jeu</button><button class="danger" data-action="remove">Retirer</button></div>`;
      const select = $("select", card);
      instSelect(select);
      $('[data-action="play"]', card).onclick = async () => {
        if (!select.value) return toast("Crée d'abord une instance.", "err");
        await call("update_instance", { name: select.value, patch: { server: server.addr } });
        await loadState();
        playOn(select.value);
      };
      $('[data-action="add"]', card).onclick = async () => {
        if (!select.value) return toast("Crée d'abord une instance.", "err");
        await call("srv_to_game", { name: select.value, addr: server.addr, label: server.name || server.addr });
        toast("Serveur ajouté à la liste Multijoueur de l'instance.", "ok");
      };
      $('[data-action="remove"]', card).onclick = async () => { await call("srv_remove", { addr: server.addr }); showMine(); };
      list.append(card);
      call("srv_ping", { addr: server.addr }, true).then((s) => {
        $(".server-status", card).textContent = s.online ? `En ligne · ${s.ping} ms` : "Hors ligne";
        $("[data-status]", card).textContent = s.online ? `${s.players}/${s.max} joueurs · ${s.version}${s.motd ? ` · ${s.motd}` : ""}` : s.err || "Serveur injoignable";
      }).catch(() => {});
    }
  }
  $("#serverRefresh", servers).onclick = showMine;
  $("#srvPal", servers).onclick = () => tab("mod");
  $("#srvForm", servers).onsubmit = async (e) => {
    e.preventDefault();
    const a = $("#serverAddr", servers).value.trim();
    if (!a) return;
    await call("srv_add", { addr: a });
    $("#serverAddr", servers).value = "";
    showMine();
  };
  $$(".srv-sugg button", servers).forEach((b) => b.onclick = async () => { await call("srv_add", { addr: b.dataset.s }); showMine(); });

  async function showPal() {
    const box = $("#palBox", servers);
    const p = await safe("pal_info");
    if (!p) { box.innerHTML = empty("Informations Paladium indisponibles."); return; }
    if (!p.windows) { box.innerHTML = empty("Le launcher officiel Paladium n'est disponible que sous Windows."); return; }
    let h = "";
    if (p.installed) {
      h += `<article class="glass panel srv-row"><div class="growc"><b>Paladium</b><p class="muted"><small>Minecraft 1.7.10 · Forge · installé</small></p><p class="muted">${fmtN(p.mods)} mods · ${fmtN(Math.round(p.size / 1048576))} Mo · fichiers du jeu mis à jour le ${esc(fmtDate(p.newest))}. Les mises à jour sont faites par le launcher officiel : SolvarixLauncher les détecte et te prévient.</p>${p.update ? `<p class="ok">Mise à jour détectée : +${p.update.add} / −${p.update.rem} / ~${p.update.mod} fichiers.</p>` : ""}</div><div class="tools"><button class="primary" data-a="play">Jouer</button><button class="primary" data-a="upd">Mettre à jour</button><button class="primary" data-a="dir">Dossier</button></div></article>`;
    } else {
      h += `<article class="glass panel srv-row"><div class="growc"><b>Paladium</b><p class="muted"><small>Minecraft 1.7.10 · Forge · non installé</small></p><p class="muted">Installe le launcher officiel de Paladium en un clic : il s'occupe du jeu et de ses mises à jour.</p></div><div class="tools"><button class="primary" data-a="install">${p.installing ? "Installation…" : "Installer"}</button></div></article>`;
    }
    for (const c of p.custom || []) {
      h += `<article class="glass panel srv-row"><div class="growc"><b>${esc(c.name)}</b><p class="muted"><small>${esc(c.exe)}${c.ok ? "" : " · introuvable"}</small></p></div><div class="tools"><button class="primary" data-a="cplay" data-exe="${esc(c.exe)}">Jouer</button><button class="danger" data-a="crm" data-exe="${esc(c.exe)}" data-name="${esc(c.name)}">Retirer</button></div></article>`;
    }
    h += `<div class="tools"><button type="button" data-a="cadd">+ Ajouter un autre launcher de serveur</button></div>`;
    box.innerHTML = h;
    box.onclick = async (e) => {
      const b = e.target.closest("button[data-a]"); if (!b) return;
      const a = b.dataset.a;
      try {
        if (a === "play") await call("pal_open", { exe: "" });
        else if (a === "upd") { await call("pal_open", { exe: "" }); toast("Le launcher officiel installe les mises à jour avant de lancer le jeu.", "ok"); }
        else if (a === "dir") await call("pal_open_dir");
        else if (a === "install") { b.disabled = true; await call("pal_install"); toast("Launcher Paladium installé.", "ok"); showPal(); }
        else if (a === "cplay") await call("pal_open", { exe: b.dataset.exe });
        else if (a === "crm") { await call("pal_remove", { name: b.dataset.name, exe: b.dataset.exe }); showPal(); }
        else if (a === "cadd") {
          const exe = await call("pal_pick_exe");
          if (!exe) return;
          const name = prompt("Nom du serveur :", "Mon serveur");
          if (name) { await call("pal_add", { name, exe }); showPal(); }
        }
      } catch (err) { /* call() affiche déjà l'erreur */ }
    };
  }

  async function showInstalledPacks() {
    const box = $("#mpInstalled", servers);
    const list = (await safe("mp_list")) || [];
    if (!list.length) { box.innerHTML = ""; return; }
    box.innerHTML = `<h3 class="srv-cap">Packs de serveur installés</h3>` + list.map((m) => `<article class="glass panel srv-row"><div class="growc"><b>${esc(m.pack)}</b><p class="muted"><small>Minecraft ${esc(m.mc)} · ${esc(m.loader)}${m.server ? " · " + esc(m.server) : ""}</small></p></div><div class="tools"><button class="primary" data-n="${esc(m.name)}">Jouer</button></div></article>`).join("");
    $$("button[data-n]", box).forEach((b) => b.onclick = () => playOn(b.dataset.n));
  }

  async function searchPacks(q) {
    const box = $("#mpResults", servers);
    box.innerHTML = empty("Recherche…");
    const r = await safe("mp_search", { query: q, offset: 0 });
    const hits = r?.hits || [];
    if (!hits.length) { box.innerHTML = empty("Aucun pack trouvé."); return; }
    box.innerHTML = hits.map((h, i) => `<article class="glass panel srv-row">${h.icon_url ? `<img src="${esc(h.icon_url)}" alt="">` : ""}<div class="growc"><b>${esc(h.title)}</b> <span class="muted">${fmtN(h.downloads)} téléchargements</span><p class="muted">${esc(h.description || "")}</p></div><div class="tools"><button class="primary" data-i="${i}">Installer</button></div></article>`).join("");
    $$("button[data-i]", box).forEach((b) => b.onclick = async () => {
      const h = hits[+b.dataset.i];
      b.disabled = true; b.textContent = "...";
      try {
        await call("mp_install", { projectId: h.project_id, title: h.title });
        b.textContent = "Installé";
        await loadState();
        showInstalledPacks();
      } catch (e) { b.disabled = false; b.textContent = "Installer"; }
    });
  }
  $("#mpForm", servers).onsubmit = (e) => { e.preventDefault(); searchPacks($("#mpQ", servers).value.trim()); };
  $("#mpImport", servers).onclick = async () => {
    try {
      const r = await call("mp_import");
      if (r) { toast("Pack importé.", "ok"); await loadState(); showInstalledPacks(); }
    } catch (e) {}
  };
  $$(".srv-chips button", servers).forEach((b) => b.onclick = () => {
    if (b.dataset.c === "Paladium") { $("#palBox", servers).scrollIntoView({ behavior: "smooth" }); return; }
    $("#mpQ", servers).value = b.dataset.c;
    searchPacks(b.dataset.c);
  });

  let hostData = null;
  const hostState = { id: "", state: "stopped" };
  async function showHost() {
    hostData = await safe("host_list");
    const sel = $("#hostSel", servers), body = $("#hostBody", servers);
    if (!hostData) { body.innerHTML = empty("Impossible de lire les serveurs hébergés."); return; }
    sel.innerHTML = "";
    for (const h of hostData.hosts) sel.add(new Option(`${h.name} — ${h.type} ${h.mc}`, h.id));
    if (hostData.last && hostData.hosts.some((h) => h.id === hostData.last)) sel.value = hostData.last;
    sel.style.display = hostData.hosts.length ? "" : "";
    if (!hostData.hosts.length) {
      body.innerHTML = `<div class="glass panel"><h3 class="reco-cap">Aucun serveur pour l'instant</h3><p>Choisis un type (Vanilla, Paper ou Fabric) et une version : le launcher télécharge le serveur, installe Java tout seul et règle le reste. Tes amis se connectent avec ton adresse, que le launcher t'aide à ouvrir sur Internet.</p><button class="primary" id="hostFirst">+ Créer mon premier serveur</button></div>`;
      $("#hostFirst", servers).onclick = openCreate;
      return;
    }
    renderHost();
  }

  function renderHost() {
    const body = $("#hostBody", servers);
    const id = $("#hostSel", servers).value;
    const h = hostData.hosts.find((x) => x.id === id);
    if (!h) { body.innerHTML = ""; return; }
    const running = hostData.status && hostData.status.id === id && hostData.status.state !== "stopped";
    const stateTxt = running ? (hostData.status.state === "online" ? `En ligne · ${hostData.status.players || 0} joueur(s)` : hostData.status.state === "starting" ? "Démarrage…" : "Arrêt…") : "Arrêté";
    body.innerHTML = `<div class="glass panel"><h3>${esc(h.name)}</h3><p class="muted">${esc(h.type)} ${esc(h.mc)} · port ${esc(h.port)} · ${esc(h.ram)} Mo de RAM · <span id="hostSt">${stateTxt}</span></p>
      <div class="tools"><button class="primary" id="hStart" ${running ? "disabled" : ""}>Démarrer</button><button id="hStop" ${running ? "" : "disabled"}>Arrêter le serveur</button><button id="hAddr">Adresse</button><button id="hUpnp">Ouvrir le port (UPnP)</button><button id="hFw">Pare-feu</button><button id="hBackup">Sauvegarder le monde</button><button id="hPlay">Jouer dessus</button><button id="hInvite">Inviter des amis</button><button id="hCfg">Réglages</button><button id="hDir">Dossier</button><button class="danger" id="hDel">Supprimer</button></div>
      <p class="muted" id="hostAddrOut"></p><div id="hostCfg" class="hidden"></div>
      <div class="host-log" id="hostLog"></div>
      <form class="tools" id="hostCmdForm"><input id="hostCmd" placeholder="Commande du serveur (ex : say bonjour, op Pseudo, whitelist add Pseudo)" style="flex:1"><button class="primary">Envoyer</button></form></div>`;
    const log = $("#hostLog", servers);
    log.textContent = (hostData.status && hostData.status.id === id ? (hostData.log || []) : []).join("\n");
    log.scrollTop = log.scrollHeight;
    $("#hStart", servers).onclick = async () => { try { await call("host_start", { id }); } catch (e) {} refreshHostSoon(); };
    $("#hStop", servers).onclick = async () => { try { await call("host_stop"); } catch (e) {} refreshHostSoon(); };
    $("#hDir", servers).onclick = () => call("host_open_dir", { id });
    $("#hPlay", servers).onclick = () => hostPlay(h);
    $("#hInvite", servers).onclick = () => hostInvite(id, h);
    $("#hCfg", servers).onclick = () => hostSettings(id, h, running);
    $("#hBackup", servers).onclick = async () => { try { toast("Sauvegarde : " + await call("host_backup", { id }), "ok"); } catch (e) {} };
    $("#hFw", servers).onclick = async () => { try { toast(`Pare-feu : règle ajoutée pour le port ${await call("host_firewall", { id })}.`, "ok"); } catch (e) {} };
    $("#hUpnp", servers).onclick = async () => { try { const r = await call("host_upnp", { id }); toast("Port ouvert sur la box" + (r?.ext ? ` (${r.ext})` : "") + ".", "ok"); } catch (e) {} };
    $("#hAddr", servers).onclick = async () => {
      try { const a = await call("host_addr", { id }); $("#hostAddrOut", servers).innerHTML = `Réseau local : <b>${esc(a.lan || "—")}</b> · Internet : <b>${esc(a.pub || "—")}</b> (donne cette adresse à tes amis après avoir ouvert le port)`; } catch (e) {}
    };
    $("#hDel", servers).onclick = async () => {
      if (!confirm(`Supprimer le serveur « ${h.name} » et tous ses fichiers ?`)) return;
      try { await call("host_delete", { id }); showHost(); } catch (e) {}
    };
    $("#hostCmdForm", servers).onsubmit = async (e) => {
      e.preventDefault();
      const t = $("#hostCmd", servers).value.trim(); if (!t) return;
      $("#hostCmd", servers).value = "";
      try { await call("host_cmd", { text: t }); } catch (err) {}
    };
  }
  // Jouer dessus : règle « Serveur à rejoindre » de l'instance courante sur ce serveur puis lance le jeu
  async function hostPlay(h) {
    const i = S.cfg.instances.find((x) => x.name === S.cfg.last) || S.cfg.instances[0];
    if (!i) return toast("Crée d'abord une instance.", "err");
    if (i.mc_version !== h.mc) toast(`Attention : ton instance est en ${i.mc_version} et le serveur en ${h.mc} : la connexion peut échouer.`, "info", 7000);
    try { await call("update_instance", { name: i.name, patch: { server: `localhost:${h.port}` } }); i.server = `localhost:${h.port}`; await call("play", { name: i.name }); } catch (e) { /* erreur déjà affichée */ }
  }
  // Inviter des amis : adresses + conseils (UPnP, pare-feu, CGNAT)
  async function hostInvite(id, h) {
    try {
      const a = await call("host_addr", { id }), port = h.port;
      const lan = a.lan ? `${a.lan}:${port}` : "", pub = a.pub ? `${a.pub}:${port}` : "";
      const cg = a.pub && /^100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\./.test(a.pub);
      const out = $("#hostAddrOut", servers);
      out.innerHTML = `Même réseau (Wi-Fi / maison) : <b>${esc(lan || "Adresse pas encore connue.")}</b><br>Internet : <b>${esc(pub || "Adresse pas encore connue.")}</b><br>` +
        `Pour que des amis hors de chez toi puissent se connecter, le port doit être ouvert sur ta box : essaie le bouton « Ouvrir le port (UPnP) ». Ouvre le port TCP ${esc(port)} manuellement dans l'interface de ta box si besoin.` +
        (cg ? `<br><b>Ton opérateur partage une adresse IP (CGNAT) : l'accès depuis Internet ne marchera pas. Utilise plutôt un VPN de jeu (ZeroTier, Radmin) ou un service de tunnel.</b>` : "");
      const txt = pub || lan; if (txt) { try { await navigator.clipboard.writeText(txt); toast("Adresse copiée : " + txt, "ok"); } catch { /* presse-papiers indisponible */ } }
    } catch (e) { /* erreur déjà affichée */ }
  }
  // Réglages du serveur (server.properties + RAM)
  const GM = [["survival", "Survie"], ["creative", "Créatif"], ["adventure", "Aventure"], ["spectator", "Spectateur"]];
  const DF = [["peaceful", "Pacifique"], ["easy", "Facile"], ["normal", "Normal"], ["hard", "Difficile"]];
  const opt = (l, v) => l.map(([k, n]) => `<option value="${k}"${k === v ? " selected" : ""}>${n}</option>`).join("");
  async function hostSettings(id, h, running) {
    const box = $("#hostCfg", servers); if (!box.classList.contains("hidden")) return box.classList.add("hidden");
    const r = await safe("host_props", { id }); if (!r) return;
    const p = r.props || {}, on = (k, d) => (p[k] === undefined ? d : p[k] === "true");
    box.classList.remove("hidden");
    box.innerHTML = `<h3>Réglages du serveur</h3>${running ? '<p class="muted">Arrête le serveur pour modifier ses réglages.</p>' : ""}<div class="host-grid">
      <label>Mode de jeu<select id="hsGm">${opt(GM, p.gamemode || "survival")}</select></label>
      <label>Difficulté<select id="hsDf">${opt(DF, p.difficulty || "normal")}</select></label>
      <label>Mémoire (RAM)<select id="hsRam">${[2048, 3072, 4096, 6144, 8192].map((m) => `<option${m === +r.ram ? " selected" : ""}>${m}</option>`).join("")}</select></label>
      <label>Joueurs max<input id="hsMax" type="number" min="1" max="200" value="${esc(p["max-players"] || 10)}"></label>
      <label>Port<input id="hsPort" type="number" min="1024" max="65535" value="${esc(r.port || p["server-port"] || 25565)}"></label>
      <label>Message du jour<input id="hsMotd" maxlength="120" value="${esc(p.motd || "")}"></label></div>
      <label class="check"><input type="checkbox" id="hsPvp"${on("pvp", true) ? " checked" : ""}> Combat entre joueurs (PvP)</label>
      <label class="check"><input type="checkbox" id="hsOnline"${on("online-mode", true) ? " checked" : ""}> Comptes Minecraft officiels uniquement (recommandé)</label>
      <label class="check"><input type="checkbox" id="hsWl"${on("white-list", false) ? " checked" : ""}> Liste blanche : seuls les joueurs que tu autorises</label>
      <div class="tools"><button class="primary" id="hsSave"${running ? " disabled" : ""}>Enregistrer</button></div>`;
    $("#hsSave", servers).onclick = async () => {
      try {
        await call("host_settings", { id, opts: { gamemode: $("#hsGm", servers).value, difficulty: $("#hsDf", servers).value, ram: +$("#hsRam", servers).value, max_players: +$("#hsMax", servers).value, port: +$("#hsPort", servers).value,
          motd: $("#hsMotd", servers).value, pvp: $("#hsPvp", servers).checked, online: $("#hsOnline", servers).checked, whitelist: $("#hsWl", servers).checked } });
        toast("Réglages enregistrés", "ok"); hostData = await safe("host_list"); renderHost();
      } catch (e) { /* erreur déjà affichée */ }
    };
  }
  let hostTimer = null;
  function refreshHostSoon() { clearTimeout(hostTimer); hostTimer = setTimeout(async () => { if (!servers.classList.contains("on") && servers.offsetParent === null) return; hostData = await safe("host_list"); if (hostData?.hosts?.length) renderHost(); }, 600); }
  $("#hostSel", servers).onchange = async () => { await safe("host_select", { id: $("#hostSel", servers).value }); renderHost(); };
  $("#hostNew", servers).onclick = openCreate;
  listen("host", ({ payload: p }) => { if (hostData) { hostData.status = p; if (servers.offsetParent !== null && $("#hostBody", servers)?.firstElementChild) renderHost(); } });
  listen("host-log", ({ payload: p }) => {
    const log = $("#hostLog", servers);
    if (!log || p.id !== $("#hostSel", servers).value) return;
    log.textContent += (log.textContent ? "\n" : "") + p.line;
    log.scrollTop = log.scrollHeight;
  });
  listen("host-note", ({ payload: p }) => toast(p.msg, p.kind === "err" ? "err" : "ok"));

  async function openCreate() {
    const box = $("#hostCreate", servers);
    box.classList.remove("hidden");
    box.innerHTML = `<h3>Nouveau serveur</h3><div class="host-grid">
      <label>Nom<input id="hcName" placeholder="Mon serveur" maxlength="40"></label>
      <label>Type<select id="hcType"><option value="vanilla">Vanilla</option><option value="paper">Paper</option><option value="fabric">Fabric</option></select></label>
      <label>Version<select id="hcMc"><option>Chargement…</option></select></label>
      <label>RAM (Mo)<select id="hcRam"><option>2048</option><option>3072</option><option>4096</option><option>6144</option><option>8192</option></select></label>
      <label>Joueurs max<input id="hcMax" type="number" min="1" max="200" value="10"></label>
      <label>Port<input id="hcPort" type="number" min="1024" max="65535" value="25565"></label>
      <label>Mode de jeu<select id="hcGm">${opt(GM, "survival")}</select></label>
      <label>Difficulté<select id="hcDf">${opt(DF, "normal")}</select></label>
      <label>Message du jour<input id="hcMotd" maxlength="120" placeholder="ex : Survie entre amis"></label></div>
      <label class="check"><input type="checkbox" id="hcPvp" checked> Combat entre joueurs (PvP)</label>
      <label class="check"><input type="checkbox" id="hcOnline" checked> Comptes Minecraft officiels uniquement (recommandé)</label>
      <label class="check"><input type="checkbox" id="hcWl"> Liste blanche : seuls les joueurs que tu autorises</label>
      <label class="check"><input type="checkbox" id="hcEula"> J'accepte le contrat de licence (EULA) de Minecraft</label>
      <div class="tools"><button class="primary" id="hcGo">Créer le serveur</button><button type="button" id="hcCancel">Annuler</button></div>`;
    $("#hcCancel", servers).onclick = () => box.classList.add("hidden");
    const vers = (await safe("host_versions")) || [];
    const mc = $("#hcMc", servers); mc.innerHTML = "";
    for (const v of vers) mc.add(new Option(v, v));
    $("#hcGo", servers).onclick = async (e) => {
      const b = e.currentTarget; b.disabled = true; b.textContent = "Préparation du serveur... (la première fois, Java peut être téléchargé)";
      try {
        await call("host_create", { opts: { name: $("#hcName", servers).value, type: $("#hcType", servers).value, mc: mc.value, ram: +$("#hcRam", servers).value, max_players: +$("#hcMax", servers).value, port: +$("#hcPort", servers).value, eula: $("#hcEula", servers).checked, gamemode: $("#hcGm", servers).value, difficulty: $("#hcDf", servers).value, motd: $("#hcMotd", servers).value, pvp: $("#hcPvp", servers).checked, online: $("#hcOnline", servers).checked, whitelist: $("#hcWl", servers).checked } });
        toast("Serveur créé.", "ok");
        box.classList.add("hidden");
        showHost();
      } catch (err) { b.disabled = false; b.textContent = "Créer le serveur"; }
    };
  }

  let recoAsked = false;
  const TIER = ["PC modeste", "PC correct", "PC puissant"];
  const reco = registerPage({
    id: "recommendations", label: "Pour toi", icon: "✧",
    html: `<header><div><h2>Pour toi</h2><p class="muted">Des shaders, mods et resource packs choisis selon ton PC, ton style de jeu et tes préférences.</p></div></header>
      <p class="reco-line" id="recoLine"></p>
      <div class="tools"><button class="primary" id="recoQ">Faire / refaire le questionnaire</button><button class="primary" id="recoRef">Actualiser</button></div>
      <div id="recoForm" class="glass panel hidden"><h3>Quelques questions pour te recommander le meilleur de Minecraft</h3><p class="muted small">Comment joues-tu ? (plusieurs choix)</p><div class="check-grid"><label class="check"><input type="checkbox" value="survival"> Survie</label><label class="check"><input type="checkbox" value="creative"> Créatif / construction</label><label class="check"><input type="checkbox" value="pvp"> PvP / mini-jeux</label><label class="check"><input type="checkbox" value="tech"> Technique / redstone</label><label class="check"><input type="checkbox" value="explore"> Exploration / aventure</label></div><div class="profile-fields"><label>Quel rendu préfères-tu ?<select id="recoLook"><option value="real">Réaliste</option><option value="vanilla">Vanilla amélioré</option><option value="cartoon">Cartoon / coloré</option><option value="any">Peu importe</option></select></label><label>Ta priorité ?<select id="recoPrio"><option value="fps">Un maximum de FPS</option><option value="bal">Équilibré</option><option value="beauty">Le plus beau possible</option></select></label><label>Tu joues...<select id="recoFreq"><option value="rare">Occasionnel</option><option value="reg">Régulier</option><option value="intense">Très souvent</option></select></label><label>Plutôt...<select id="recoMulti"><option value="solo">Solo</option><option value="friends">Avec des amis</option><option value="servers">Serveurs publics</option></select></label></div><button class="primary" id="recoSave">OK</button></div>
      <p class="muted" id="recoProf"></p>
      <div id="recoResults"></div>`,
    onShow: async () => {
      const known = await loadProfile();
      if (!known && !recoAsked) { recoAsked = true; $("#recoForm", reco).classList.remove("hidden"); return; }   // premier passage : le questionnaire s'ouvre tout seul, comme dans le Python
      runReco();
    },
  });
  async function loadProfile() {
    const p = (await safe("reco_profile_get")) || {};
    const styles = new Set(p.styles || []);
    $$(".check-grid input", reco).forEach((i) => { i.checked = styles.has(i.value); });
    $("#recoLook", reco).value = p.look || "any";
    $("#recoPrio", reco).value = p.prio || "bal";
    $("#recoFreq", reco).value = p.freq || "reg";
    $("#recoMulti", reco).value = p.multi || "solo";
    return styles.size > 0;
  }
  async function runReco() {
    const i = S.cfg.instances.find((x) => x.name === S.cfg.last) || S.cfg.instances[0];
    const root = $("#recoResults", reco);
    if (!i) { $("#recoLine", reco).textContent = ""; root.innerHTML = empty("Crée d'abord une instance."); return; }
    $("#recoLine", reco).textContent = `Instance : ${i.name} · ${i.mc_version} ${i.loader || ""}`.trim();
    root.innerHTML = empty("Recherche de recommandations…");
    const r = await safe("reco_build", { name: i.name });
    if (!r) { root.innerHTML = empty("Impossible de charger les recommandations (connexion ?)"); return; }
    $("#recoProf", reco).textContent = `Profil détecté : ${TIER[r.tier] || ""}`;
    root.innerHTML = "";
    for (const [key, title, kind] of [["shaders", "Shaders recommandés", "shader"], ["mods", "Mods recommandés", "mod"], ["packs", "Resource packs recommandés", "resourcepack"]]) {
      const items = (r[key] || []).filter((it) => !window.Shop?.isPadMod?.(it));
      if (!items.length) continue;
      const sec = document.createElement("section");
      sec.innerHTML = `<h3 class="reco-cap">${title}</h3>`;
      for (const it of items) {
        const row = document.createElement("article");
        row.className = "glass panel srv-row";
        row.innerHTML = `<div class="growc"><b>${esc(it.title || it.slug)}</b> <span class="muted">${fmtN(it.downloads)} téléchargements</span><p class="muted">${esc(it.description || "")}</p></div><div class="tools"><button class="primary">Installer</button></div>`;
        const b = $("button", row);
        b.onclick = async () => {
          b.disabled = true; b.textContent = "...";
          try { await call("mr_install", { name: i.name, pid: it.id, kind }); b.textContent = "✔"; toast("Installé : " + it.slug, "ok", 5000); } catch (e) { b.disabled = false; b.textContent = "Indisponible"; }
        };
        sec.append(row);
      }
      root.append(sec);
    }
  }
  $("#recoQ", reco).onclick = () => $("#recoForm", reco).classList.toggle("hidden");
  $("#recoRef", reco).onclick = runReco;
  $("#recoSave", reco).onclick = async () => {
    const styles = $$(".check-grid input:checked", reco).map((x) => x.value);
    await call("reco_profile_set", { styles, look: $("#recoLook", reco).value, prio: $("#recoPrio", reco).value, freq: $("#recoFreq", reco).value, multi: $("#recoMulti", reco).value });
    toast("Préférences enregistrées.", "ok");
    $("#recoForm", reco).classList.add("hidden");
    runReco();
  };

  // LIGNE « LIVE » (barre latérale)
  (async () => {
    const v = await call("versions", {}, true).catch(() => null);
    if (!v?.latest) return;
    const apply = () => {
      const el = $("#ver"); if (!el) return false;
      if (!/Rust/.test(el.textContent) || el.dataset.live) return !!el.dataset.live;
      el.dataset.live = "1";
      el.innerHTML = `Live : release ${esc(v.latest.release)} / snapshot ${esc(v.latest.snapshot)}<br>${esc(el.textContent)}`;
      return true;
    };
    for (let n = 0; n < 40 && !apply(); n++) await new Promise((r) => setTimeout(r, 250));
  })();
})();
