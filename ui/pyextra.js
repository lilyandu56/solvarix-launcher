// Compléments « version Python » : Nouveautés (journal du launcher), Paramètres à onglets,
// Options vidéo, À propos, réglages généraux (langue, taille du texte, clé CurseForge, mode développeur).
(() => {
  const SX = window.Solvarix;
  const { registerPage, call, toast, esc } = SX;
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const main = $("main");
  main.dataset.sub = "general";

  // Nouveautés = journal du launcher (CHANGELOG.md)
  const inl = (s) => esc(s).replace(/\*\*(.+?)\*\*/g, "<b>$1</b>").replace(/`(.+?)`/g, "<code>$1</code>");
  function md(t) {
    const out = []; let ul = false;
    const close = () => { if (ul) { out.push("</ul>"); ul = false; } };
    for (const raw of t.split(/\r?\n/)) {
      const l = raw.trimEnd();
      if (l.startsWith("# ")) { close(); out.push(`<h3 class="wn-t">${inl(l.slice(2))}</h3>`); }
      else if (l.startsWith("## ")) { close(); out.push(`<h4 class="wn-v">${inl(l.slice(3))}</h4>`); }
      else if (/^\s*[-*] /.test(l)) { if (!ul) { out.push("<ul>"); ul = true; } out.push(`<li>${inl(l.replace(/^\s*[-*] /, ""))}</li>`); }
      else if (l.trim()) { close(); out.push(`<p>${inl(l)}</p>`); }
    }
    close();
    return out.join("");
  }
  let wnDone = false;
  registerPage({
    id: "whatsnew", label: "Nouveautés du launcher", icon: "★", group: "tools",
    html: `<header><h2>Nouveautés du launcher</h2></header><article class="glass panel wn" id="wnBody"><p class="muted">Chargement…</p></article>`,
    async onShow(sec) {
      if (wnDone) return;
      try {
        const r = await fetch("changelog.md");
        $("#wnBody", sec).innerHTML = md(await r.text());
        wnDone = true;
      } catch (e) { $("#wnBody", sec).innerHTML = `<p class="muted">Journal indisponible : ${esc(String(e))}</p>`; }
    },
  });

  registerPage({
    id: "about", label: "À propos", icon: "i", group: "tools",
    html: `<article class="glass panel about"><h2>Solvarix Launcher</h2><p class="muted" id="abVer"></p><p class="muted" id="abMc"></p><p class="muted" id="abData"></p><div class="btns"><button class="primary" id="abNew">Quoi de neuf ?</button></div><p class="muted small">Créés par WiraXx et Bartaci.</p><p class="muted small">Launcher non officiel. Minecraft est une marque de Mojang Studios / Microsoft.</p></article>`,
    onShow(sec) {
      const v = (($("#ver")?.textContent || "").match(/v?(\d[\w.\-]*)/) || [])[1] || "";
      $("#abVer", sec).textContent = "Version " + v;
      const p = $("#paths")?.textContent || "";
      const m = p.match(/Données\s*:\s*(.*?)\s+[—–-]\s+Jeu\s*:\s*(.*)$/);
      $("#abMc", sec).textContent = "Dossier Minecraft partagé : " + (m ? m[2] : p);
      $("#abData", sec).textContent = "Données du launcher : " + (m ? m[1] : "");
      $("#abNew", sec).onclick = () => SX.goto("whatsnew");
    },
  });

  // Options vidéo (options.txt de l'instance)
  const NUM = [
    ["renderDistance", "Distance d'affichage (chunks)", 2, 32, 12],
    ["simulationDistance", "Distance de simulation (chunks)", 5, 32, 12],
    ["maxFps", "FPS maximum (260 = illimité)", 10, 260, 120],
    ["guiScale", "Échelle de l'interface (0 = auto)", 0, 6, 0],
    ["gamma", "Luminosité (%)", 0, 100, 50],
  ];
  const BOOL = [
    ["fullscreen", "Plein écran", false],
    ["enableVsync", "Synchronisation verticale (VSync)", true],
    ["bobView", "Balancement de la vue en marchant", true],
    ["autoJump", "Saut automatique", false],
  ];
  const instName = () => SX.curInst()?.name || "";
  const instLine = () => { const i = SX.curInst(); return i ? `Instance : ${i.name} · ${i.mc_version} ${String(SX.LOADER_NAMES?.[i.loader] || i.loader).toLowerCase()}` : "Aucune instance"; };
  async function loadOpts(sec) {
    $("#opInst", sec).textContent = instLine();
    const name = instName();
    if (!name) return;
    const r = await call("opts_read", { name });
    const o = r?.opts || {};
    for (const [k, , , , d] of NUM) {
      const raw = o[k]; let v = raw === undefined ? d : Number(raw);
      if (k === "gamma") v = Math.round((raw === undefined ? 0.5 : v) * 100);
      $(`[data-k="${k}"]`, sec).value = Number.isFinite(v) ? v : d;
    }
    for (const [k, , d] of BOOL) $(`[data-k="${k}"]`, sec).checked = o[k] === undefined ? d : o[k] === "true";
  }
  registerPage({
    id: "options", label: "Options", icon: "☰", group: "tools",
    html: `<article class="glass panel opts"><h2>Options</h2><p class="muted">Règle les options vidéo les plus utiles sans lancer le jeu (ferme Minecraft avant de sauvegarder).</p><p class="inst-line" id="opInst"></p><div class="opbox">${
      NUM.map(([k, l, mn, mx]) => `<div class="oprow"><span>${l}</span><input type="number" data-k="${k}" min="${mn}" max="${mx}"></div>`).join("")
    }${BOOL.map(([k, l]) => `<label class="check"><input type="checkbox" data-k="${k}"> ${l}</label>`).join("")
    }</div><div class="btns"><button class="primary" id="opSave">Enregistrer</button><button id="opReload">Recharger</button><button id="opOpen">Ouvrir options.txt</button></div></article>`,
    onShow(sec) { loadOpts(sec).catch((e) => toast(String(e), "err")); },
    init(sec) {
      $("#opReload", sec).onclick = () => loadOpts(sec).catch((e) => toast(String(e), "err"));
      $("#opOpen", sec).onclick = () => call("opts_open", { name: instName() }).catch((e) => toast(String(e), "err"));
      $("#opSave", sec).onclick = async () => {
        const upd = {};
        for (const [k, , mn, mx] of NUM) {
          let v = Number($(`[data-k="${k}"]`, sec).value);
          if (!Number.isFinite(v)) continue;
          v = Math.min(mx, Math.max(mn, v));
          upd[k] = k === "gamma" ? String((v / 100).toFixed(2)) : String(Math.round(v));
        }
        for (const [k] of BOOL) upd[k] = $(`[data-k="${k}"]`, sec).checked ? "true" : "false";
        try { await call("opts_write", { name: instName(), upd }); toast("Options enregistrées.", "ok"); }
        catch (e) { toast(String(e), "err"); }
      };
    },
  });

  const head = document.createElement("div");
  head.id = "sethead"; head.className = "hidden";
  head.innerHTML = `<h1>Paramètres</h1><div id="settabs"></div>`;
  $("#mchead").after(head);
  const SET = [
    ["general", "Général", () => sub("general")],
    ["accounts", "Comptes", () => sub("accounts")],
    ["about", "À propos", () => SX.goto("about"), true],
    ["options", "Options", () => SX.goto("options")],
    ["boost", "Boost FPS", () => SX.goto("boost")],
    ["share", "Partage", () => SX.goto("share"), true],
  ];
  function sub(k) { main.dataset.sub = k; SX.goto("settings"); }
  const box = $("#settabs");
  for (const [id, label, fn, extra] of SET) {
    const b = document.createElement("button");
    b.dataset.t = id; b.textContent = label; b.onclick = fn;
    if (extra) b.classList.add("extra");
    box.append(b);
  }
  const plus = document.createElement("button");
  plus.dataset.t = "plus"; plus.textContent = "Plus +";
  const menu = document.createElement("div");
  menu.id = "setPlus"; menu.className = "hidden";
  for (const [id, label] of [["about", "À propos"], ["share", "Partage"]]) {
    const m = document.createElement("button");
    m.textContent = label; m.onclick = () => { menu.classList.add("hidden"); SX.goto(id); };
    menu.append(m);
  }
  plus.onclick = (e) => { e.stopPropagation(); menu.style.left = plus.offsetLeft + "px"; menu.classList.toggle("hidden"); };
  document.addEventListener("click", () => menu.classList.add("hidden"));
  box.append(plus, menu);

  function sync(page) {
    const key = page === "settings" ? (main.dataset.sub || "general") : page;
    $$("#settabs > button").forEach((b) => b.classList.toggle("on", b.dataset.t === key));
  }

  // Paramètres > Général : réglages ajoutés
  function bindCheck(c, key, def, after) {
    c.checked = !!SX.opt(key, def);
    c.onchange = async () => { await SX.setOpt(key, c.checked); after?.(); };
  }
  function applyText() {
    const z = { normal: 1, large: 1.12, xl: 1.25 }[SX.opt("text_size", "normal")] || 1;
    document.body.style.zoom = z === 1 ? "" : String(z);
  }
  function buildGeneral() {
    const panel = $("#page-settings .cols > .panel:nth-child(2)");
    if (!panel || panel.dataset.py) return;
    panel.dataset.py = "1";
    $("h3", panel).textContent = "Paramètres du launcher";
    const themeLbl = $("label", panel);
    const lang = document.createElement("div");
    lang.innerHTML = `<label>Langue</label><select id="setLang"><option value="auto">Automatique</option><option value="fr">Français</option><option value="en">English</option><option value="es">Español</option><option value="de">Deutsch</option><option value="pt">Português</option></select>`;
    themeLbl.before(lang);
    const txt = document.createElement("div");
    txt.innerHTML = `<label>Taille du texte</label><select id="setText"><option value="normal">Normal</option><option value="large">Grand</option><option value="xl">Très grand</option></select>`;
    $("#themes", panel).after(txt);
    const lastCheck = $$("label.check", panel).pop();
    const extra = document.createElement("div");
    extra.innerHTML = `
      <label class="check"><input type="checkbox" id="setDaily"> Mise à jour automatique quotidienne (versions, actualités, notes de mise à jour)</label>
      <label class="check"><input type="checkbox" id="setDev"> Mode développeur : affiche la Console</label>
      <label>CurseForge : ta propre clé API (recommandé)</label>
      <input id="setCf" placeholder="Ta clé API CurseForge (gratuite sur console.curseforge.com)">
      <p class="muted small">Une clé partagée est intégrée mais elle a une limite de requêtes : utilise la tienne pour éviter les blocages.</p>
      <div class="btns"><button class="primary" id="setRefresh">Actualiser maintenant</button></div>
      <p class="muted small" id="setLast"></p>`;
    lastCheck.after(extra);
    $("#setLang").value = SX.opt("lang", "auto");
    $("#setLang").onchange = (e) => SX.setOpt("lang", e.target.value);
    $("#setText").value = SX.opt("text_size", "normal");
    $("#setText").onchange = async (e) => { await SX.setOpt("text_size", e.target.value); applyText(); };
    bindCheck($("#setDaily"), "daily_update", true);
    bindCheck($("#setDev"), "show_dev", false);
    const cf = $("#setCf");
    cf.value = SX.opt("curseforge_key", "");
    cf.onchange = () => SX.setOpt("curseforge_key", cf.value.trim());
    const last = () => { const t = SX.opt("last_refresh", 0); $("#setLast").textContent = t ? "Dernière actualisation : " + new Date(t).toLocaleString("fr-FR") : ""; };
    last();
    $("#setRefresh").onclick = async () => {
      try {
        SX.S.news = await call("news", { force: true }, true);
        await SX.loadState();
        await SX.setOpt("last_refresh", Date.now());
        last(); toast("Actualisé.", "ok");
      } catch (e) { toast(String(e), "err"); }
    };
    $$("label.check", panel).forEach((l) => { const t = l.textContent; if (/Afficher snapshots/.test(t)) l.lastChild.textContent = " Afficher les versions historiques de Minecraft: Java Edition dans le Launcher"; });
  }
  buildGeneral();
  setTimeout(() => { applyText(); buildGeneral(); }, 900);

  window.PyExtra = { sync };
  sync(main.dataset.page || "home");
})();
