// Navigation adaptative (rail, barre du bas), instances sur l'accueil, raccourcis, hors-ligne.
// Chargé après app.js : utilise ses globales ($, $$, el, esc, S, goto, toast, call, listen).
(() => {
  const body = document.body;
  const mobile = matchMedia("(max-width: 720px)");
  const narrow = matchMedia("(max-width: 980px)");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;

  // en localStorage et pas dans la config : ça dépend de l'écran de cette machine
  const pref = (k, d) => {
    try { return JSON.parse(localStorage.getItem("sx." + k)) ?? d; } catch { return d; }
  };
  const setPref = (k, v) => {
    try { localStorage.setItem("sx." + k, JSON.stringify(v)); } catch {}
  };

  function layout() {
    body.classList.toggle("sx-mobile", mobile.matches);
    body.classList.toggle("sx-rail",
      !mobile.matches && (narrow.matches || pref("collapsed", false)));
    $("#sxCollapse").title =
      (pref("collapsed", false) ? "Déployer" : "Réduire") + " le menu (Ctrl+B)";
    for (const b of $$("#nav button[data-page]")) {
      b.title = $("span", b)?.textContent.trim() || "";
    }
  }

  function toggleRail() {
    setPref("collapsed", !pref("collapsed", false));
    layout();
    syncPrefs();
  }

  function addCollapseButton() {
    const side = $(".side");
    const b = el("button", "", "<i>«</i><span>Réduire le menu</span>");
    b.id = "sxCollapse";
    b.type = "button";
    b.onclick = toggleRail;
    side.insertBefore(b, $(".ver", side) || $(".acct", side));
  }

  const TABS = [
    ["home", "⌂", "Jouer"], ["instances", "▣", "Instances"],
    ["content", "⬢", "Mods"], ["skins", "☺", "Skins"],
  ];
  const curPage = () => ($("main > .page.on")?.id || "page-home").slice(5);

  function addTabs() {
    const bar = el("div");
    bar.id = "sxTabs";
    bar.setAttribute("role", "navigation");
    bar.setAttribute("aria-label", "Navigation principale");
    for (const [page, icon, label] of TABS) {
      const b = el("button", "", `<i aria-hidden="true">${icon}</i><span>${label}</span>`);
      b.type = "button";
      b.dataset.page = page;
      b.onclick = () => { closeSheet(); goto(page); };
      bar.append(b);
    }
    const more = el("button", "", '<i aria-hidden="true">☰</i><span>Plus</span>');
    more.id = "sxMore";
    more.type = "button";
    more.setAttribute("aria-haspopup", "dialog");
    more.onclick = () => ($("#sxSheet:not(.hidden)") ? closeSheet() : openSheet());
    bar.append(more);
    body.append(bar);
  }

  function syncTabs() {
    const cur = curPage();
    for (const b of $$("#sxTabs button[data-page]")) {
      b.classList.toggle("on", b.dataset.page === cur);
      if (b.dataset.page === cur) b.setAttribute("aria-current", "page");
      else b.removeAttribute("aria-current");
    }
    $("#sxMore").classList.toggle("on", !TABS.some(([p]) => p === cur));
  }

  function avatarCopy() {
    const av = el("span", "avatar");
    const src = $("#avatar canvas");
    if (!src) { av.textContent = $("#avatar")?.textContent || "?"; return av; }
    const c = document.createElement("canvas");
    c.width = src.width;
    c.height = src.height;
    c.getContext("2d").drawImage(src, 0, 0);
    av.append(c);
    return av;
  }

  function openSheet() {
    let sheet = $("#sxSheet");
    if (!sheet) {
      sheet = el("div", "hidden",
        '<div class="sx-sheet-bg"></div><div class="sx-sheet-card" role="dialog" aria-modal="true" aria-label="Menu"></div>');
      sheet.id = "sxSheet";
      $(".sx-sheet-bg", sheet).onclick = closeSheet;
      const card = $(".sx-sheet-card", sheet);
      let y0 = null;
      card.addEventListener("touchstart", (e) => {
        y0 = card.scrollTop <= 0 ? e.touches[0].clientY : null;
      }, { passive: true });
      card.addEventListener("touchend", (e) => {
        if (y0 != null && e.changedTouches[0].clientY - y0 > 70) closeSheet();
        y0 = null;
      }, { passive: true });
      body.append(sheet);
    }
    const card = $(".sx-sheet-card", sheet);
    const cur = curPage();
    card.innerHTML = '<div class="sx-grab"></div>';

    const acc = el("button", "sx-acct");
    acc.type = "button";
    acc.append(avatarCopy());
    acc.insertAdjacentHTML("beforeend",
      `<span><b>${esc($("#accName")?.textContent || "Compte")}</b>` +
      `<small>${esc($("#accSub")?.textContent || "")}</small></span>`);
    acc.onclick = () => { closeSheet(); goto("settings"); };
    card.append(acc);

    for (const group of $$("#nav .nav-group")) {
      // les entrées du mode développeur sont masquées par CSS ou par .hidden
      const items = $$("button[data-page]", group)
        .filter((b) => getComputedStyle(b).display !== "none" && !b.classList.contains("hidden"));
      if (!items.length) continue;
      const title = $("label", group)?.textContent.trim();
      if (title) card.append(el("h5", "", esc(title)));
      const grid = el("div", "sx-grid");
      for (const b of items) {
        const icon = esc($("i", b)?.textContent || "•");
        const label = esc($("span", b)?.textContent.trim() || b.dataset.page);
        const btn = el("button", b.dataset.page === cur ? "on" : "",
          `<i aria-hidden="true">${icon}</i><span>${label}</span>`);
        btn.type = "button";
        btn.onclick = () => { closeSheet(); goto(b.dataset.page); };
        grid.append(btn);
      }
      card.append(grid);
    }
    sheet.classList.remove("hidden");
    $("#sxMore").setAttribute("aria-expanded", "true");
    card.scrollTop = 0;
  }

  function closeSheet() {
    $("#sxSheet")?.classList.add("hidden");
    $("#sxMore").setAttribute("aria-expanded", "false");
  }

  // temps de jeu : mesuré ici, le backend ne le garde pas par instance
  let session = null;
  let ticker = 0;
  const times = () => pref("playtime", {});
  const pad = (n) => String(n).padStart(2, "0");
  const clock = (ms) => {
    const s = Math.floor(ms / 1000);
    return `${pad(Math.floor(s / 3600))}:${pad(Math.floor(s / 60) % 60)}:${pad(s % 60)}`;
  };
  const duration = (ms) => {
    const m = Math.round(ms / 60000);
    if (m < 1) return "< 1 min";
    return m >= 60 ? `${Math.floor(m / 60)} h ${pad(m % 60)}` : `${m} min`;
  };
  function ago(ts) {
    const m = (Date.now() - ts) / 60000;
    if (m < 1.5) return "à l'instant";
    if (m < 60) return `il y a ${Math.round(m)} min`;
    const h = m / 60;
    if (h < 24) return `il y a ${Math.round(h)} h`;
    const d = h / 24;
    if (d < 2) return "hier";
    if (d < 30) return `il y a ${Math.round(d)} j`;
    return new Date(ts).toLocaleDateString("fr-FR", { day: "numeric", month: "short" });
  }

  function tick() {
    if (!session?.t) return;
    const t = clock(Date.now() - session.t);
    const label = $("#sxTimer");
    if (label) label.textContent = `En jeu depuis ${t}`;
    document.title = `Solvarix · en jeu ${t}`;
  }
  function setIdle() {
    body.classList.toggle("sx-idle", document.hidden || body.classList.contains("sx-playing"));
  }
  function gameStarted() {
    if (session) session.t = Date.now();
    if (!$("#sxTimer")) {
      const label = el("span", "", "En jeu");
      label.id = "sxTimer";
      $(".playinfo")?.append(label);
    }
    body.classList.add("sx-playing");
    setIdle();
    clearInterval(ticker);
    tick();
    ticker = setInterval(tick, 1000);
  }
  function gameStopped() {
    clearInterval(ticker);
    body.classList.remove("sx-playing");
    document.title = "Solvarix";
    setIdle();
    session = null;
  }
  function gameExit() {
    if (session?.t) {
      const all = times();
      const r = all[session.name] || { total: 0, last: 0 };
      r.total += Date.now() - session.t;
      r.last = Date.now();
      all[session.name] = r;
      setPref("playtime", all);
    }
    gameStopped();
    drawShelf();
  }

  const ram = (mb) => `${(mb / 1024).toFixed(mb % 1024 ? 1 : 0)} Go`;

  function pick(name, play) {
    const sel = $("#instSel");
    if (sel.value !== name) {
      sel.value = name;
      sel.dispatchEvent(new Event("change"));
    }
    if (play) $("#playBtn").click();
  }

  function toggleFav(name) {
    const f = pref("fav", []);
    setPref("fav", f.includes(name) ? f.filter((n) => n !== name) : [...f, name]);
    drawShelf();
  }

  function drawShelf() {
    const home = $("#page-home");
    if (!S.cfg) return;
    let box = $("#sxShelf");
    let cap = $("#sxShelfCap");
    if (!box) {
      const news = $(":scope > h3.cap:not(.sx-cap)", home);
      cap = el("h3", "cap sx-cap",
        '<span>Mes instances</span><button type="button" title="Gérer les instances">Gérer</button>');
      cap.id = "sxShelfCap";
      $("button", cap).onclick = () => goto("instances");
      box = el("div", "sx-shelf");
      box.id = "sxShelf";
      home.insertBefore(cap, news);
      home.insertBefore(box, news);
    }
    const list = S.cfg.instances || [];
    const show = pref("shelf", true) && list.length > 0;
    cap.classList.toggle("hidden", !show);
    box.classList.toggle("hidden", !show);
    box.innerHTML = "";
    if (!show) return;

    const cur = $("#instSel").value;
    const favs = pref("fav", []);
    const played = times();
    // épinglées d'abord, l'ordre d'origine sinon (le tri est stable)
    const sorted = [...list].sort((a, b) => favs.includes(b.name) - favs.includes(a.name));
    for (const i of sorted) {
      const t = played[i.name];
      const fav = favs.includes(i.name);
      const last = t?.last
        ? `Dernière partie ${ago(t.last)} · ${duration(t.total)} de jeu`
        : "Pas encore lancée ici";
      const card = el("article", "sx-inst" + (i.name === cur ? " on" : ""));
      card.dataset.loader = i.loader;
      card.dataset.name = i.name;
      card.tabIndex = 0;
      card.setAttribute("role", "button");
      card.setAttribute("aria-label", `Sélectionner ${i.name}`);
      card.innerHTML =
        `<div class="sx-tile" aria-hidden="true">${esc(i.name.trim().charAt(0).toUpperCase() || "?")}</div>` +
        `<div class="sx-meta"><b>${esc(i.name)}</b>` +
        `<small>${esc(LOADER_NAMES[i.loader] || i.loader)} ${esc(i.mc_version)} · ${ram(i.ram || 0)}</small>` +
        `<small>${esc(last)}</small></div>` +
        `<div class="sx-acts">` +
        `<button type="button" class="sx-fav${fav ? " on" : ""}" aria-pressed="${fav}" ` +
        `title="${fav ? "Retirer des favoris" : "Épingler en premier"}">★</button>` +
        `<button type="button" class="sx-dir" title="Ouvrir le dossier du jeu" ` +
        `aria-label="Ouvrir le dossier de ${esc(i.name)}">▤</button>` +
        `<button type="button" class="sx-go primary" title="Lancer ${esc(i.name)}" ` +
        `aria-label="Lancer ${esc(i.name)}">▶</button></div>`;
      card.onclick = () => pick(i.name, false);
      card.onkeydown = (e) => {
        if ((e.key === "Enter" || e.key === " ") && e.target === card) {
          e.preventDefault();
          pick(i.name, false);
        }
      };
      $(".sx-go", card).onclick = (e) => { e.stopPropagation(); pick(i.name, true); };
      $(".sx-fav", card).onclick = (e) => { e.stopPropagation(); toggleFav(i.name); };
      $(".sx-dir", card).onclick = (e) => {
        e.stopPropagation();
        call("open_folder", { name: i.name, sub: "" }, true)
          .catch(() => toast("Impossible d'ouvrir le dossier", "err"));
      };
      box.append(card);
    }
  }

  function showSkeleton() {
    const news = $("#homeNews");
    if (news?.children.length === 1 && news.firstElementChild.matches("p.muted")) {
      news.innerHTML = '<div class="card sx-skel" aria-hidden="true"><div class="img"></div>' +
        '<div class="body"><i></i><i></i><i class="s"></i></div></div>'.repeat(4);
    }
  }

  function checkNetwork() {
    let bar = $("#sxNet");
    if (!navigator.onLine) {
      if (bar) return;
      bar = el("div", "sx-net",
        "⚠ Hors connexion : actualités, recherche de mods et skins en ligne indisponibles.");
      bar.id = "sxNet";
      bar.setAttribute("role", "status");
      body.append(bar);
    } else if (bar) {
      bar.remove();
      toast("Connexion rétablie", "ok", 3000);
      if (!S.news) loadNews(true);
    }
  }

  const KEYS = [
    ["Ctrl", "K", "Recherche rapide (pages, instances, actions)"],
    ["Ctrl", "Entrée", "Lancer Minecraft"],
    ["Ctrl", "B", "Réduire / déployer le menu"],
    ["Ctrl", "1 – 8", "Aller à une page du menu"],
    ["?", "", "Afficher cette aide"],
    ["Échap", "", "Fermer une fenêtre"],
  ];

  function closeKeys() { $("#sxKeys")?.remove(); }

  function showKeys() {
    if ($("#sxKeys")) return closeKeys();
    const rows = KEYS.map(([a, b, what]) =>
      `<dt><kbd>${esc(a)}</kbd>${b ? `<kbd>${esc(b)}</kbd>` : ""}</dt><dd>${esc(what)}</dd>`);
    const m = el("div", "modal sx-keys",
      '<div class="glass dialog" role="dialog" aria-modal="true" aria-label="Raccourcis clavier">' +
      `<h3>Raccourcis clavier</h3><dl>${rows.join("")}</dl>` +
      '<div class="btns end"><button type="button" class="primary">Fermer</button></div></div>');
    m.id = "sxKeys";
    m.onmousedown = (e) => { if (e.target === m) closeKeys(); };
    $("button", m).onclick = closeKeys;
    body.append(m);
    $("button", m).focus();
  }

  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") { closeSheet(); closeKeys(); return; }
    if (e.target.closest?.("input, textarea, select, [contenteditable='true']")) return;
    const mod = e.ctrlKey || e.metaKey;
    if (mod && e.key === "Enter") {
      e.preventDefault();
      const play = $("#playBtn");
      if (!play.disabled) play.click();
    } else if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "b") {
      e.preventDefault();
      if (!mobile.matches) toggleRail();
    } else if (!mod && !e.altKey && e.key === "?") {
      e.preventDefault();
      showKeys();
    }
  });

  function applyPrefs() {
    body.dataset.density = pref("density", "normal");
    body.classList.toggle("sx-eco", pref("eco", reduced));
    layout();
    drawShelf();
  }

  function syncPrefs() {
    if (!$("#sxPrefs")) return;
    $("#sxDensity").value = pref("density", "normal");
    $("#sxEco").checked = pref("eco", reduced);
    $("#sxRailOpt").checked = pref("collapsed", false);
    $("#sxShelfOpt").checked = pref("shelf", true);
  }

  function addPrefs() {
    if ($("#sxPrefs")) return;
    const panel = $("#themes")?.closest(".panel");
    if (!panel) return;
    const box = el("div", "sx-prefs",
      "<h4>Affichage</h4>" +
      '<div class="row"><span>Densité de l\'interface</span><select id="sxDensity">' +
      '<option value="normal">Confortable</option><option value="compact">Compact</option></select></div>' +
      '<label class="check"><input type="checkbox" id="sxEco"> Mode économie : aucune animation (PC modeste, batterie)</label>' +
      '<label class="check"><input type="checkbox" id="sxRailOpt"> Menu latéral réduit (icônes seules)</label>' +
      '<label class="check"><input type="checkbox" id="sxShelfOpt"> Afficher « Mes instances » sur l\'accueil</label>' +
      '<p class="muted small">Astuce : appuie sur <kbd>?</kbd> pour voir les raccourcis clavier.</p>');
    box.id = "sxPrefs";
    panel.append(box);
    $("#sxDensity").onchange = (e) => { setPref("density", e.target.value); applyPrefs(); };
    $("#sxEco").onchange = (e) => { setPref("eco", e.target.checked); applyPrefs(); };
    $("#sxRailOpt").onchange = (e) => { setPref("collapsed", e.target.checked); layout(); };
    $("#sxShelfOpt").onchange = (e) => { setPref("shelf", e.target.checked); drawShelf(); };
    syncPrefs();
  }

  // entrées ajoutées à la recherche rapide (palette.js)
  function actions() {
    const eco = () => pref("eco", reduced);
    const compact = () => pref("density", "normal") === "compact";
    const list = [
      ["Mode économie", eco() ? "Actuellement activé · réactiver les animations" : "Désactiver toutes les animations", "◐",
        () => { setPref("eco", !eco()); applyPrefs(); syncPrefs(); }],
      ["Densité compacte", compact() ? "Revenir à l'affichage confortable" : "Afficher plus d'informations à l'écran", "≡",
        () => { setPref("density", compact() ? "normal" : "compact"); applyPrefs(); syncPrefs(); }],
      ["Raccourcis clavier", "Aide : touche ?", "⌨", showKeys],
    ];
    if (!mobile.matches) list.push(["Réduire / déployer le menu", "Ctrl+B", "«", toggleRail]);
    return list;
  }
  window.SolvarixPro = { actions };

  addCollapseButton();
  addTabs();
  applyPrefs();
  showSkeleton();
  checkNetwork();
  syncTabs();

  mobile.addEventListener("change", () => { layout(); if (!mobile.matches) closeSheet(); });
  narrow.addEventListener("change", layout);
  addEventListener("online", checkNetwork);
  addEventListener("offline", checkNetwork);
  document.addEventListener("visibilitychange", setIdle);

  $("#playBtn").addEventListener("click", () => {
    const name = $("#instSel").value;
    if (name) session = { name, t: null };
  });
  listen("game-started", gameStarted);
  listen("game-exit", gameExit);
  listen("game-error", gameStopped);

  // la liste d'instances est reconstruite par app.js après get_state
  const sel = $("#instSel");
  new MutationObserver(drawShelf).observe(sel, { childList: true });
  sel.addEventListener("change", () => {
    for (const c of $$(".sx-inst")) c.classList.toggle("on", c.dataset.name === sel.value);
  });
  drawShelf();

  // les pages changent par la classe « on »
  let frame = 0;
  new MutationObserver(() => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(syncTabs);
  }).observe($("main"), { attributes: true, attributeFilter: ["class"], subtree: true });

  addPrefs();
  new MutationObserver(addPrefs).observe($("#page-settings"), { childList: true, subtree: true });
})();
