// Habillage « version Python » : barre latérale à 4 entrées, onglets Minecraft, héros panorama, bandeau de jeu.
(() => {
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const S = () => window.Solvarix;

  // page -> entrée de la barre latérale / onglet Minecraft
  const OUTER = { news: "news", whatsnew: "notes", settings: "settings", options: "settings", boost: "settings", share: "settings", about: "settings" };
  // menu « Plus + » comme la version Python ; les outils développeur n'apparaissent qu'avec « Mode développeur »
  const PLUS = ["notes", "stats", "servers", "worlds", "screenshots", "recommendations"];
  const DEV = ["console"];
  const PLUS_LABEL = { notes: "Notes de mise à jour" };
  const plusLabel = (pg) => PLUS_LABEL[pg] || $(`#nav button[data-page="${pg}"] span`)?.textContent || pg;
  const TABS = [
    ["home", "Jouer", () => S().goto("home")],
    ["instances", "Configurations", () => S().goto("instances")],
    ["mod", "Mods", () => kind("mod")],
    ["resourcepack", "Resource packs", () => kind("resourcepack")],
    ["shader", "Shaders", () => kind("shader")],
    ["skins", "Skins", () => S().goto("skins")],
  ];
  const CORE = new Set(["home", "news", "instances", "content", "skins", "notes", "settings"]);
  let cur = "home", plusOpen = false;

  function kind(k) {
    const b = $(`#kindTabs button[data-kind="${k}"]`);
    if (b && !b.classList.contains("on")) b.click();
    S().goto("content");
    sync("content");
  }

  function tabOf(page) {
    if (page === "home") return "home";
    if (page === "instances") return "instances";
    if (page === "skins") return "skins";
    if (page === "content") return $("#kindTabs button.on")?.dataset.kind || "mod";
    if (PLUS.includes(page) || DEV.includes(page)) return page;
    return "plus";
  }

  function buildTabs() {
    const box = $("#mctabs");
    box.innerHTML = "";
    for (const [id, label, fn] of TABS) {
      const b = document.createElement("button");
      b.dataset.t = id; b.textContent = label; b.onclick = fn;
      box.append(b);
    }
    // l'élément choisi dans « Plus + » prend la place d'un onglet, comme en Python
    for (const pg of [...PLUS, ...DEV]) {
      const b = document.createElement("button");
      b.dataset.t = pg; b.className = "extra"; b.textContent = plusLabel(pg);
      b.onclick = () => S().goto(pg);
      box.append(b);
    }
    const p = document.createElement("button");
    p.dataset.t = "plus"; p.textContent = "Plus +";
    p.onclick = (e) => { e.stopPropagation(); togglePlus(); };
    box.append(p);
    const menu = document.createElement("div");
    menu.id = "plusMenu"; menu.className = "hidden";
    box.append(menu);
  }

  function togglePlus(force) {
    plusOpen = force ?? !plusOpen;
    const menu = $("#plusMenu");
    menu.classList.toggle("hidden", !plusOpen);
    if (!plusOpen) return;
    menu.innerHTML = "";
    const pages = [...PLUS, ...(S().opt("show_dev", false) ? DEV : [])];
    pages.filter((pg) => $(`#nav button[data-page="${pg}"]`)).forEach((pg) => {
      const m = document.createElement("button");
      m.textContent = plusLabel(pg);
      m.onclick = () => { togglePlus(false); S().goto(pg); };
      menu.append(m);
    });
    const btn = $('#mctabs button[data-t="plus"]');
    menu.style.left = btn.offsetLeft + "px";
  }
  document.addEventListener("click", () => { if (plusOpen) togglePlus(false); });

  function sync(page) {
    cur = page || cur;
    const outer = OUTER[cur] || "mc";
    $$("#pyNav button").forEach((b) => b.classList.toggle("on", b.dataset.py === outer));
    const mc = outer === "mc";
    $("#mchead").classList.toggle("hidden", !mc);
    $("#sethead")?.classList.toggle("hidden", outer !== "settings");
    $("main").classList.toggle("mc", mc);
    $("main").classList.toggle("st", outer === "settings");
    $("main").dataset.page = cur;
    window.PyExtra?.sync(cur);
    const t = tabOf(cur);
    $$("#mctabs > button").forEach((b) => b.classList.toggle("on", b.dataset.t === t));
    if (cur === "home") requestAnimationFrame(sizePano);
  }

  // panorama + logo (lus dans le jar du jeu)
  let panoDone = false;
  const loadImg = (src) => new Promise((ok, ko) => { const i = new Image(); i.onload = () => ok(i); i.onerror = ko; i.src = src; });
  const flat = (img) => {
    const c = document.createElement("canvas"); c.width = c.height = 16;
    const g = c.getContext("2d"); g.drawImage(img, 0, 0, 16, 16);
    const d = g.getImageData(0, 0, 16, 16).data; let mn = 255, mx = 0;
    for (let i = 0; i < d.length; i += 4) { const v = d[i] + d[i + 1] + d[i + 2]; mn = Math.min(mn, v); mx = Math.max(mx, v); }
    return mx - mn < 40;
  };
  async function loadPano() {
    if (panoDone) return;
    panoDone = true;
    try {
      const inst = S().curInst?.();
      const skip = [];
      for (let n = 0; n < 16; n++) {
        const a = await S().call("title_assets", { version: inst?.installed_id || inst?.mc_version || "", skip }, true);
        if (!a) return;
        if (n === 0) { if (a.logo) $("#mcLogo").src = a.logo; if (a.edition) $("#mcEdition").src = a.edition; }
        if (!a.faces.length) { skip.push(a.version); continue; }
        const faces = await Promise.all(a.faces.map(loadImg));
        if (faces.some((x) => x.width < 16 || flat(x))) { skip.push(a.version); continue; }
        const fw = faces[0].width, fh = faces[0].height;
        const cv = document.createElement("canvas");
        cv.width = fw * 8; cv.height = fh;
        const g = cv.getContext("2d");
        for (let k = 0; k < 8; k++) g.drawImage(faces[k % 4], k * fw, 0);
        $("#pano").style.backgroundImage = `url(${cv.toDataURL("image/jpeg", .9)})`;
        $("#pano").dataset.ratio = fw / fh;
        sizePano();
        return;
      }
    } catch (e) { panoDone = false; }
  }
  function sizePano() {
    const hero = $("#hero"), p = $("#pano");
    if (!hero || !p) return;
    const h = hero.clientHeight || 400;
    p.style.setProperty("--loop", Math.round(4 * h * (Number(p.dataset.ratio) || 1)) + "px");
  }
  window.addEventListener("resize", sizePano);

  // galerie (dossier gallery, comme la version Python)
  // cycle de 10,8 s : dézoom lent 112 % -> 100 %, fondu enchaîné pendant les 1,2 dernières secondes
  const CYC = 10800, FADE = 1200;
  let shotRun = 0, shotTimers = [], heroDone = false;
  async function shotUrl(name) {
    const img = await loadImg(await S().call("hero_shot", { name }, true));
    const w = Math.min(1280, img.naturalWidth), h = Math.round(img.naturalHeight * w / img.naturalWidth);
    const c = document.createElement("canvas"); c.width = w; c.height = h;
    c.getContext("2d").drawImage(img, 0, 0, w, h);
    return new Promise((ok) => c.toBlob((b) => ok(URL.createObjectURL(b)), "image/jpeg", .9));
  }
  async function startShots(names) {
    shotTimers.forEach(clearTimeout); shotTimers = [];
    const run = ++shotRun;
    const q = names.slice(), pool = [];
    const load = async () => { while (q.length) { const u = await shotUrl(q.shift()).catch(() => null); if (u) return u; } return null; };
    const first = await load();
    if (!first || run !== shotRun) return false;
    pool.push(first);
    (async () => { for (;;) { const u = await load(); if (!u || run !== shotRun) return; pool.push(u); } })();
    const layers = $$("#shots i");
    let c = 0, i = 0;
    const zoom = (el) => {
      el.style.transition = "none"; el.style.transform = "scale(1.12)"; void el.offsetWidth;
      el.style.transition = `transform ${CYC}ms linear`; el.style.transform = "scale(1)";
    };
    layers.forEach((l) => { l.style.transition = "none"; l.style.opacity = "0"; l.style.transform = "scale(1.12)"; });
    layers[0].style.backgroundImage = `url(${first})`; layers[0].style.opacity = "1"; layers[0].style.zIndex = 1;
    $("#hero").classList.add("has-shots");
    zoom(layers[0]);
    const phase = () => {
      shotTimers.push(setTimeout(() => {
        if (run !== shotRun) return;
        if (pool.length < 2) { phase(); return; } // une seule image : elle reste affichée
        const cur = layers[c], nxt = layers[1 - c];
        i = (i + 1) % pool.length;
        nxt.style.backgroundImage = `url(${pool[i]})`;
        nxt.style.transition = "none"; nxt.style.transform = "scale(1.12)"; nxt.style.opacity = "0";
        nxt.style.zIndex = 2; cur.style.zIndex = 1; void nxt.offsetWidth;
        nxt.style.transition = `opacity ${FADE}ms linear`; nxt.style.opacity = "1";
        shotTimers.push(setTimeout(() => {
          if (run !== shotRun) return;
          cur.style.transition = "none"; cur.style.opacity = "0";
          zoom(nxt); c = 1 - c; phase();
        }, FADE));
      }, CYC - FADE));
    };
    phase();
    return true;
  }
  async function loadHero() {
    if (heroDone) return;
    heroDone = true;
    let ok = false;
    try {
      const names = await S().call("hero_shots", { n: 8 }, true);
      if (names?.length) ok = await startShots(names);
    } catch (e) {}
    // le logo vient du jar du jeu (comme draw_logo en Python) ; le panorama ne s'affiche que sans galerie
    loadPano();
    // images du jour téléchargées en arrière-plan (Modrinth), puis diaporama relancé avec les nouvelles
    S().call("gallery_fetch", {}, true).then(async (got) => {
      if (!got) return;
      const names = await S().call("hero_shots", { n: 8 }, true);
      if (names?.length) await startShots(names);
    }).catch(() => {});
  }

  // promo (première actualité) + infos de jeu
  function news(n) {
    $$("#homeNews .tag").forEach((tg) => { const i = tg.textContent.lastIndexOf(" · "); if (i >= 0) tg.textContent = tg.textContent.slice(i + 3); });
    const e = (n?.news || [])[0];
    const pr = $("#promo");
    if (!e) { pr.classList.add("hidden"); return; }
    $("#promoT").textContent = e.title || "";
    $("#promoP").textContent = e.text || "";
    $("#promoB").onclick = () => e.link && S().call("open_url", { url: e.link });
    pr.classList.remove("hidden");
  }
  function state() {
    const i = S().curInst?.();
    const L = S().LOADER_NAMES || {};
    $("#playInfo").innerHTML = i ? `${i.mc_version} · ${String(L[i.loader] || i.loader).toLowerCase()}<br>RAM ${i.ram} Mo${i.playtime ? " · " + Math.floor(i.playtime / 3600) + " h " + String(Math.floor(i.playtime % 3600 / 60)).padStart(2, "0") + " min de jeu" : ""}` : "";
    loadHero();
  }
  function theme(color, pal) {   // pal = [accent, accent2, accent3, accent-d, on] (palette d'un thème de la boutique), sinon dérivée de la couleur
    const r = document.documentElement.style;
    const mix = (c, to, k) => "#" + [0, 2, 4].map((o) => {
      const a = parseInt(c.slice(1 + o, 3 + o), 16), b = parseInt(to.slice(1 + o, 3 + o), 16);
      return Math.round(a + (b - a) * k).toString(16).padStart(2, "0");
    }).join("");
    r.setProperty("--accent2", mix(color, "#ffffff", .22));
    r.setProperty("--accent3", mix(color, "#ffffff", .45));
    r.setProperty("--accent-d", mix(color, "#000000", .35));
    const [R, G, B] = [1, 3, 5].map((o) => parseInt(color.slice(o, o + 2), 16) / 255);
    const lum = 0.2126 * R + 0.7152 * G + 0.0722 * B;
    r.setProperty("--on", lum > 0.45 ? "#1b2a00" : "#ffffff");
    if (pal && pal.length >= 5) ["--accent", "--accent2", "--accent3", "--accent-d", "--on"].forEach((n, i) => r.setProperty(n, pal[i]));
    // le logo (vert d'origine, teinte ≈105°) suit la couleur du launcher
    const mx = Math.max(R, G, B), mn = Math.min(R, G, B), d = mx - mn;
    let hue = 0;
    if (d) hue = mx === R ? 60 * (((G - B) / d) % 6) : mx === G ? 60 * ((B - R) / d + 2) : 60 * ((R - G) / d + 4);
    const rot = Math.round((hue + 360 - 105) % 360);
    const sat = d / (mx || 1) < 0.15 ? 0 : 1.1;
    $$(".brand img").forEach((i) => { i.style.filter = `hue-rotate(${rot}deg) saturate(${sat})`; });
  }

  buildTabs();
  // Configurations : mêmes libellés et mêmes boutons que la version Python
  { const h = $("#page-instances h2"); if (h) h.textContent = "Configurations";
    const row = $("#instPanel .btns");
    if (row) for (const id of ["newInst", "addOfficial"]) { const b = $("#" + id); if (b) { b.textContent = id === "newInst" ? "Nouvelle instance" : ".minecraft"; row.insertBefore(b, $("#openGame")); } }
    const b2 = $("#openGame"); if (b2) b2.textContent = "Dossier"; }
  $$("#pyNav button").forEach((b) => b.addEventListener("click", () => {
    const k = b.dataset.py;
    if (k === "mc") { if (OUTER[cur]) S().goto("home"); }
    else S().goto({ notes: "whatsnew" }[k] || k);
  }));
  $("#moreBtn").onclick = () => S().goto("instances");
  $("#instSel").addEventListener("change", () => setTimeout(state, 0));
  window.PySkin = { sync, news, state, theme };
  sync("home");
  setTimeout(async () => {
    try {
      if (!S().opt("lime_default", false)) { await S().setOpt("theme", "minecraft"); await S().setOpt("lime_default", true); await S().loadState(); }
    } catch (e) {}
    state();
  }, 800);
})();
