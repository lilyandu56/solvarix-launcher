// Solvarix — interface. Toute la logique lourde est en Rust (src-tauri/src) ; ici : affichage et appels `invoke`.
"use strict";
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const el = (tag, cls, html) => { const e = document.createElement(tag); if (cls) e.className = cls; if (html != null) e.innerHTML = html; return e; };

// Les couleurs du launcher s'achètent dans la boutique (shop.js, window.Shop). Seul le vert citron d'origine est gratuit.
const DEFAULT_THEME = ["Vert citron", "#a8e10c"];
const PRESETS = {
  "": "",
  g1: "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20 -XX:G1HeapWastePercent=5 -XX:G1MixedGCCountTarget=4 -XX:InitiatingHeapOccupancyPercent=15 -XX:G1MixedGCLiveThresholdPercent=90 -XX:G1RSetUpdatingPauseTimePercent=5 -XX:SurvivorRatio=32 -XX:+PerfDisableSharedMem -XX:MaxTenuringThreshold=1",
  low: "-XX:+UseSerialGC -XX:MinHeapFreeRatio=10 -XX:MaxHeapFreeRatio=30",
};
const LOADER_NAMES = { vanilla: "Vanilla", solvarix: "Solvarix (BETA)", fabric: "Fabric", quilt: "Quilt", forge: "Forge", neoforge: "NeoForge", legacyfabric: "Legacy Fabric", optifine: "OptiFine" };

const S = { cfg: null, ramTotal: 8192, ramAvailable: 0, cpuThreads: 1, versions: null, news: null, kind: "mod", mrOffset: 0, mrQuery: "", panelInst: "", skin: null, cape: null, activeCape: null, playing: false, busy: 0, quickWorld: null };
let resourceRefreshTimer = null;

function toast(msg, kind = "info", ms = 4200) {
  const t = el("div", "toast " + kind); t.textContent = msg;
  $("#toasts").append(t); setTimeout(() => t.remove(), ms);
}
async function call(cmd, args = {}, quiet = false) {
  try { return await invoke(cmd, args); }
  catch (e) { if (!quiet) toast(String(e), "err", 7000); throw e; }
}
const opt = (k, d) => (S.cfg && k in S.cfg ? S.cfg[k] : d);
async function setOpt(k, v) { S.cfg[k] = v; await call("set_option", { key: k, value: v }); }
const curInst = () => S.cfg?.instances.find((i) => i.name === $("#instSel").value) || null;
const fmtDate = (s) => { const d = new Date(s); return isNaN(d) ? String(s || "") : d.toLocaleDateString((window.SXI18N?.locale() || "fr-FR"), { day: "numeric", month: "long", year: "numeric" }); };
const fmtSize = (n) => (n > 1048576 ? (n / 1048576).toFixed(1) + " Mo" : Math.max(1, Math.round(n / 1024)) + " Ko");
const fmtNum = (n) => (n >= 1e6 ? (n / 1e6).toFixed(1) + " M" : n >= 1e3 ? Math.round(n / 1e3) + " k" : String(n));

function sanitize(html) {
  const d = new DOMParser().parseFromString(String(html || ""), "text/html");
  d.querySelectorAll("script,style,iframe,object,embed,link,meta,form,base").forEach((e) => e.remove());
  d.querySelectorAll("*").forEach((n) => {
    for (const a of [...n.attributes]) {
      const k = a.name.toLowerCase();
      if (k.startsWith("on") || ((k === "href" || k === "src") && !/^(https?:|data:image\/|#)/i.test(a.value.trim()))) n.removeAttribute(a.name);
    }
  });
  return d.body.innerHTML;
}

function goto(page) {
  $$("#nav button").forEach((b) => b.classList.toggle("on", b.dataset.page === page));
  $$(".page").forEach((p) => p.classList.toggle("on", p.id === "page-" + page));
  if (page === "settings") {
    refreshResourceInfo();
    if (!resourceRefreshTimer) resourceRefreshTimer = setInterval(refreshResourceInfo, 10000);
  } else if (resourceRefreshTimer) {
    clearInterval(resourceRefreshTimer);
    resourceRefreshTimer = null;
  }
  if (page === "content") refreshContent();
  if (page === "skins") loadSkins();
  if (page === "instances") renderInstList();
  if (page === "console") { const l = $("#log"); l.scrollTop = l.scrollHeight; }
}
$("#nav").addEventListener("click", (e) => { const b = e.target.closest("button"); if (b) goto(b.dataset.page); });
$("#acct").addEventListener("click", () => (window.AccountPanel ? window.AccountPanel.toggle() : goto("settings")));

async function loadState() {
  const st = await call("get_state");
  S.cfg = st.config; S.ramTotal = st.ram_total; S.ramAvailable = st.ram_available ?? 0; S.cpuThreads = st.cpu_threads ?? 1; S.playing = st.playing;
  if (!opt("theme_migrated", false)) {
    if (!opt("theme") || opt("theme") === "solar") await setOpt("theme", "minecraft");
    await setOpt("theme_migrated", true);
  }
  $("#ver").textContent = `v${st.version} · Solvarix (Rust)`;
  $("#paths").textContent = `Données : ${st.root} — Jeu : ${st.mc_dir}`;
  await window.Shop?.migrateTheme?.();   // anciennes couleurs des paramètres -> inventaire de la boutique (une seule fois)
  applyTheme(); renderAccount(); renderInstSelect(); renderSettings();
}

function applyTheme() {
  const k = opt("theme", "minecraft");
  const owned = k !== "minecraft" && window.Shop?.themePalette?.(k);      // palette du thème acheté (sinon : défaut)
  const color = owned ? owned[0] : DEFAULT_THEME[1];
  document.documentElement.style.setProperty("--accent", color);
  const rgb = color.slice(1).match(/.{2}/g).map((v) => parseInt(v, 16) / 255);
  const max = Math.max(...rgb), min = Math.min(...rgb), delta = max - min;
  let hue = 0;
  if (delta) {
    if (max === rgb[0]) hue = 60 * (((rgb[1] - rgb[2]) / delta) % 6);
    else if (max === rgb[1]) hue = 60 * ((rgb[2] - rgb[0]) / delta + 2);
    else hue = 60 * ((rgb[0] - rgb[1]) / delta + 4);
  }
  const rotate = (hue - 105 + 360) % 360;
  window.PySkin?.theme?.(color, owned || null);   // dégradés, texte sur accent et logo suivent le thème
}

function renderAccount() {
  const a = S.cfg.account || {};
  const ms = a.mode === "microsoft";
  const name = ms ? a.username : a.offline_name || "Player";
  const sub = ms ? "Compte Microsoft" : "Hors-ligne";
  for (const [n, s, av] of [["#accName", "#accSub", "#avatar"], ["#accName2", "#accSub2", "#avatar2"]]) {
    $(n).textContent = name; $(s).textContent = sub; $(av).textContent = (name || "?")[0].toUpperCase();
  }
  paintAvatar();
  $("#playWho").textContent = name;
  $("#msLogin").textContent = ms ? "Changer de compte Microsoft" : "Se connecter avec Microsoft";
  $("#msLogout").classList.toggle("hidden", !ms);
  $("#offline").checked = !ms;
  $("#offName").value = a.offline_name || "";
  $("#clientId").value = a.client_id || "";
}

function renderInstSelect() {
  const sel = $("#instSel"); sel.innerHTML = "";
  for (const i of S.cfg.instances) {
    const o = el("option"); o.value = i.name; o.textContent = `${i.name} — ${i.mc_version} ${LOADER_NAMES[i.loader] || i.loader}`; sel.append(o);
  }
  if (!S.cfg.instances.length) { const o = el("option"); o.value = ""; o.textContent = "Aucune instance : crée-en une"; sel.append(o); }
  sel.value = S.cfg.last && S.cfg.instances.some((i) => i.name === S.cfg.last) ? S.cfg.last : S.cfg.instances[0]?.name || "";
  $("#welcomeWizard").classList.toggle("hidden", S.cfg.instances.length > 0);
  $(".playbar").classList.toggle("hidden", !S.cfg.instances.length);
  updatePlayInfo();
  window.PySkin?.state?.();
}
$("#welcomeNewInst").onclick = () => $("#newInst").click();
function updatePlayInfo() {
  const i = curInst();
  $("#playInfo").textContent = i ? `${LOADER_NAMES[i.loader] || i.loader} ${i.mc_version} · ${i.ram} Mo` : "";
}
$("#instSel").addEventListener("change", async () => {
  S.cfg.last = $("#instSel").value; updatePlayInfo();
  await call("select_instance", { name: S.cfg.last }, true).catch(() => {});
  if ($("#page-content").classList.contains("on")) refreshContent();
});

let lastStatus = "";
function setBusy(on) {
  S.busy = Math.max(0, S.busy + (on ? 1 : -1));
  const active = S.busy > 0 || S.playing;
  $("#progWrap").classList.toggle("on", active);
  if (!active) { $("#prog").style.width = "0"; $("#progWrap").classList.remove("indef"); }
}
listen("progress", ({ payload: p }) => {
  if (p.status) { lastStatus = p.status; $("#status").textContent = p.total ? `${p.status} — ${p.done}/${p.total}` : p.status; }
  const w = $("#progWrap");
  if (p.total) { w.classList.remove("indef"); $("#prog").style.width = (100 * p.done / p.total).toFixed(1) + "%"; }
  else w.classList.add("indef");
});

const logBuf = [];
let logPending = false;
function log(line) {
  logBuf.push(line);
  if (logPending) return;
  logPending = true;
  requestAnimationFrame(() => {
    const box = $("#log");
    const stick = box.scrollTop + box.clientHeight >= box.scrollHeight - 30;
    const frag = document.createDocumentFragment();
    for (const l of logBuf.splice(0)) {
      const d = el("div"); d.textContent = l;
      if (/ERROR|Exception|FATAL|\bat [\w.$]+\(/.test(l)) d.className = "err"; else if (/WARN/.test(l)) d.className = "warn";
      frag.append(d);
    }
    box.append(frag);
    while (box.childElementCount > 5000) box.firstElementChild.remove();
    if (stick) box.scrollTop = box.scrollHeight;
    logPending = false;
  });
}
listen("log", ({ payload }) => log(payload));
$("#logClear").onclick = () => ($("#log").innerHTML = "");
$("#logCopy").onclick = async () => { await navigator.clipboard.writeText($("#log").innerText); toast("Console copiée", "ok"); };
$("#kill").onclick = () => call("kill_game");

function setPlaying(on) {
  S.playing = on;
  const b = $("#playBtn");
  b.classList.toggle("busy", on); b.disabled = on;
  b.textContent = on ? "EN COURS…" : "JOUER";
  setBusy(false);
}
$("#playBtn").onclick = async () => {
  const i = curInst();
  if (!i) { toast("Crée d'abord une instance."); goto("instances"); return; }
  setPlaying(true); $("#progWrap").classList.add("on", "indef");
  log(`——— Lancement de ${i.name} (${i.mc_version} ${i.loader}) ———`);
  const world = S.quickWorld;
  S.quickWorld = null;
  try { await call("play", { name: i.name, world }); } catch { setPlaying(false); }
};
listen("skin-changed", ({ payload: p }) => {
  S.skin = p.file; S.activeSkin = p.file;
  loadSkins();
  toast(p.error ? `Skin changé en jeu (${p.file}), non appliqué au compte : ${p.error}` : `Skin changé en jeu : ${p.file}${p.applied ? " (appliqué au compte)" : ""}`, p.error ? "warn" : "ok", 6000);
});
listen("game-started", () => { $("#progWrap").classList.remove("on"); $("#playBtn").textContent = "EN JEU"; });
$("#miniplayerBtn").onclick = () => call("open_miniplayer");
listen("server-online", ({ payload }) => toast(`${payload.name || payload.addr} est en ligne !`, "ok", 8000));
listen("game-exit", async ({ payload: code }) => {
  setPlaying(false);
  $("#status").textContent = code === 0 || code === -1 ? "Minecraft s'est fermé." : `Minecraft s'est arrêté avec une erreur (code ${code}).`;
  if (code !== 0 && code !== -1) { toast(`Minecraft s'est arrêté (code ${code}). Détails dans la console.`, "err", 8000); goto("console"); }
  await loadState();
});
listen("game-error", ({ payload }) => {
  setPlaying(false); $("#status").textContent = "Échec du lancement.";
  log("ERREUR : " + payload); toast(payload, "err", 9000);
});

function newsCard(e) {
  const c = el("div", "card");
  c.innerHTML = `<div class="img"></div><div class="body"><div class="tag">${esc(e.tag)} · ${esc(fmtDate(e.date))}</div><h4>${esc(e.title)}</h4><p>${esc(e.text)}</p></div>`;
  if (e.img) c.firstChild.style.backgroundImage = `url("${encodeURI(e.img)}")`;
  if (e.link) c.onclick = () => call("open_url", { url: e.link });
  return c;
}
function filteredNews() {
  const r0 = opt("news_range", "all"); const r = r0 === "365" ? "all" : r0;
  const min = r === "all" || r === "custom" ? 0 : Date.now() - Number(r) * 864e5;
  return (S.news?.news || []).filter((e) => { const t = Date.parse(e.date); return !isNaN(t) && t >= min; });
}
function renderNews() {
  const list = filteredNews();
  const home = $("#homeNews"); home.innerHTML = "";
  (S.news?.news || []).slice(0, 4).forEach((e) => home.append(newsCard(e)));
  if (!home.childElementCount) home.innerHTML = '<p class="muted">Aucune actualité sur cette période.</p>';
  const g = $("#newsGrid"); g.innerHTML = "";
  list.forEach((e) => g.append(newsCard(e)));
  $("#newsCount").textContent = `${list.length} article(s)`;
  renderNotes();
  window.PySkin?.news?.(S.news);
}
async function loadNews(force = false) {
  try { S.news = await call("news", { force }, true); renderNews(); }
  catch (e) { $("#homeNews").innerHTML = `<p class="muted">Actualités indisponibles : ${esc(e)}</p>`; }
}
$("#newsRange").onchange = async () => { await setOpt("news_range", $("#newsRange").value); renderNews(); };
$("#newsRefresh").onclick = () => loadNews(true);

function renderNotes() {
  const ul = $("#notesList"); ul.innerHTML = "";
  for (const n of (S.news?.java || []).slice(0, 300)) {
    const li = el("li", "", `<b>${esc(n.title)}</b><small>${esc(n.type)} · ${esc(fmtDate(n.date))}</small>`);
    li.onclick = () => {
      $$("#notesList li").forEach((x) => x.classList.remove("on")); li.classList.add("on");
      $("#noteBody").innerHTML = `<h2>${esc(n.title)}</h2>${n.img ? `<img src="${esc(n.img)}" alt="">` : ""}${sanitize(n.body)}`;
    };
    ul.append(li);
  }
}
$("#noteBody").addEventListener("click", (e) => {
  const a = e.target.closest("a[href^='http']"); if (a) { e.preventDefault(); call("open_url", { url: a.href }); }
});

function renderInstList() {
  const ul = $("#instList"); ul.innerHTML = "";
  if (!S.panelInst || !S.cfg.instances.some((i) => i.name === S.panelInst)) S.panelInst = $("#instSel").value || S.cfg.instances[0]?.name || "";
  for (const i of S.cfg.instances) {
    const li = el("li", i.name === S.panelInst ? "on" : "", `<b>${esc(i.name)}</b><small>${esc(LOADER_NAMES[i.loader] || i.loader)} ${esc(i.mc_version)}</small>`);
    li.onclick = () => { S.panelInst = i.name; renderInstList(); };
    ul.append(li);
  }
  const i = S.cfg.instances.find((x) => x.name === S.panelInst);
  $("#instPanel").classList.toggle("hidden", !i);
  if (!i) { ul.innerHTML = '<li class="muted">Aucune instance.</li>'; return; }
  $("#instTitle").textContent = i.name;
  $("#instMeta").textContent = `${LOADER_NAMES[i.loader] || i.loader} · Minecraft ${i.mc_version}${i.installed_id ? " · installée (" + i.installed_id + ")" : " · pas encore installée"}`;
  const max = Math.max(2048, S.ramTotal - 1024);
  $("#ram").max = max; $("#ram").value = Math.min(i.ram, max); $("#ramLbl").textContent = `${$("#ram").value} Mo`;
  $("#jvm").value = i.jvm || ""; $("#server").value = i.server || ""; $("#auto").checked = !!i.auto; $("#ramAuto").checked = !!i.ram_auto;
  $("#preset").value = Object.keys(PRESETS).find((k) => k && PRESETS[k] === i.jvm) || "";
  loadInstMods(i);
}
async function loadInstMods(i) {
  const ul = $("#instModsList"); if (!ul) return;
  if (i.loader === "vanilla") { ul.innerHTML = '<li class="muted">Les mods demandent un loader (Fabric, Quilt…).</li>'; return; }
  const files = await call("local_files", { name: i.name, kind: "mod" }, true).catch(() => []);
  ul.innerHTML = "";
  if (!files.length) { ul.innerHTML = '<li class="muted">Aucun mod installé.</li>'; return; }
  for (const f of files) {
    const li = el("li", f.enabled ? "" : "off", `<span title="${esc(f.name)}">${esc(f.name)}</span><small class="muted">${fmtSize(f.size)}</small>`);
    const t = el("button", "", f.enabled ? "Désactiver" : "Activer");
    t.onclick = async () => { await call("toggle_file", { name: i.name, kind: "mod", file: f.file }); loadInstMods(i); };
    li.append(t); ul.append(li);
  }
}
$("#ram").oninput = () => ($("#ramLbl").textContent = `${$("#ram").value} Mo`);
$("#preset").onchange = () => ($("#jvm").value = PRESETS[$("#preset").value]);
$("#saveInst").onclick = async () => {
  await call("update_instance", { name: S.panelInst, patch: { ram: +$("#ram").value, jvm: $("#jvm").value, server: $("#server").value, auto: $("#auto").checked, ram_auto: $("#ramAuto").checked } });
  await loadState(); renderInstList(); toast("Instance enregistrée", "ok");
};
$("#preinstall").onclick = async () => {
  const n = S.panelInst; setBusy(true); $("#progWrap").classList.add("indef");
  try { const id = await call("preinstall", { name: n }); toast(`${n} est prête (${id})`, "ok"); await loadState(); renderInstList(); }
  finally { setBusy(false); }
};
$("#verifyFiles").onclick = async () => {
  const n = S.panelInst; setBusy(true); $("#progWrap").classList.add("indef");
  try { await call("verify_files", { name: n }); toast(`Fichiers de ${n} vérifiés et réparés.`, "ok"); await loadState(); renderInstList(); }
  catch (e) { toast(String(e), "err"); }
  finally { setBusy(false); }
};
$("#openGame").onclick = () => call("open_folder", { name: S.panelInst, sub: "" });
$("#openBackups").onclick = () => call("open_dir", { which: "backups" });
$("#backup").onclick = async () => {
  setBusy(true);
  try { const p = await call("backup_worlds", { name: S.panelInst }); toast(p ? "Sauvegarde créée :\n" + p : "Aucun monde à sauvegarder.", p ? "ok" : "info"); }
  finally { setBusy(false); }
};
$("#delInst").onclick = async () => {
  if (!confirm(`Retirer l'instance « ${S.panelInst} » de la liste ?\n(les fichiers du jeu ne sont pas supprimés)`)) return;
  await call("delete_instance", { name: S.panelInst }); S.panelInst = ""; await loadState(); renderInstList();
};
$("#dupInst").onclick = async () => {
  const newName = prompt("Nom de la copie :", `${S.panelInst} (copie)`);
  if (!newName || !newName.trim()) return;
  setBusy(true);
  try {
    const n = await call("inst_duplicate", { name: S.panelInst, newName: newName.trim(), folders: ["mods", "config", "resourcepacks", "shaderpacks"] });
    S.panelInst = n; await loadState(); renderInstList(); toast(`Instance dupliquée : ${n}`, "ok");
  } catch (e) { toast(String(e), "err"); }
  finally { setBusy(false); }
};
$("#addOfficial").onclick = async () => {
  const vs = await call("official_versions");
  if (!vs.length) return toast("Aucune version dans .minecraft");
  const v = prompt("Version déjà installée dans .minecraft :\n\n" + vs.join("\n"), vs[vs.length - 1]);
  if (!v) return;
  if (!vs.includes(v.trim())) return toast("Version introuvable : " + v, "err");
  S.panelInst = await call("add_official", { id: v.trim() }); await loadState(); renderInstList();
};

// nouvelle instance
async function fillVersions() {
  const sel = $("#niVer"), prev = sel.value, loader = $("#niLoader").value;
  sel.innerHTML = "<option>Chargement…</option>"; sel.disabled = true; $("#niOk").disabled = true;
  if (!S.versions) S.versions = await call("versions").catch(() => null);
  let ids = (S.versions?.versions || []).filter((v) => $("#niSnap").checked || v.type === "release").map((v) => v.id);
  let tip = "";
  if (loader !== "vanilla") {
    const sup = await call("loader_versions", { loader }, true).catch(() => null);
    if (sup) { const s = new Set(sup); ids = ids.filter((i) => s.has(i)); } else tip = "Liste du loader indisponible (hors ligne) : toutes les versions sont affichées.";
  }
  sel.innerHTML = ""; ids.forEach((id) => { const o = el("option"); o.value = o.textContent = id; sel.append(o); });
  if (ids.includes(prev)) sel.value = prev;
  if (!ids.length) tip = "Aucune version disponible pour ce loader." + ($("#niSnap").checked ? "" : " Coche « Afficher snapshots et anciennes versions ».");
  $("#niTip").textContent = tip; sel.disabled = !ids.length; $("#niOk").disabled = !ids.length;
}
$("#newInst").onclick = () => {
  const max = Math.max(2048, S.ramTotal - 1024);
  $("#niRam").max = max; $("#niRam").value = Math.min(4096, max); $("#niRamLbl").textContent = `${$("#niRam").value} Mo`;
  $("#niSnap").checked = !!opt("show_old", false);
  $("#modal").classList.remove("hidden"); fillVersions();
};
$("#niRam").oninput = () => ($("#niRamLbl").textContent = `${$("#niRam").value} Mo`);
$("#niLoader").onchange = fillVersions; $("#niSnap").onchange = fillVersions;
$("#niCancel").onclick = () => $("#modal").classList.add("hidden");
$("#niOk").onclick = async () => {
  let ver = $("#niVer").value;
  if ($("#niAuto").checked) ver = [...$("#niVer").options].map((o) => o.value).find((v) => S.versions.versions.some((x) => x.id === v && x.type === "release")) || ver;
  const name = await call("create_instance", { name: $("#niName").value, mcVersion: ver, loader: $("#niLoader").value, ram: +$("#niRam").value, auto: $("#niAuto").checked });
  $("#modal").classList.add("hidden"); S.panelInst = name; await loadState(); renderInstList(); toast(`Instance « ${name} » créée`, "ok");
};

// mods / packs / shaders
$("#kindTabs").addEventListener("click", (e) => {
  const b = e.target.closest("button"); if (!b) return;
  S.kind = b.dataset.kind; $$("#kindTabs button").forEach((x) => x.classList.toggle("on", x === b));
  setTeam(false); $("#mrResults").innerHTML = ""; S.mrOffset = 0; refreshContent();
});
async function refreshContent() {
  const select = $("#contentInstance");
  const selected = select.value;
  select.innerHTML = "";
  for (const instance of S.cfg.instances) select.add(new Option(`${instance.name} — ${instance.mc_version}`, instance.name));
  select.value = S.cfg.instances.some((instance) => instance.name === selected)
    ? selected
    : curInst()?.name || S.cfg.instances[0]?.name || "";
  const i = S.cfg.instances.find((instance) => instance.name === select.value);
  $("#contentInst").textContent = i ? `Instance : ${i.name} — ${LOADER_NAMES[i.loader] || i.loader} ${i.mc_version}` : "Aucune instance sélectionnée.";
  if (!i) return;
  if (S.kind === "mod") $("#contentInst").textContent += i.loader === "vanilla"
    ? " · les mods de cette instance demandent un loader (Fabric, Quilt…)"
    : " · activation et désactivation propres à cette instance";
  loadLocal();
  if (!$("#mrResults").childElementCount) mrSearch(true);
}
$("#contentInstance").addEventListener("change", () => {
  $("#mrResults").innerHTML = "";
  $("#mrMore").classList.add("hidden");
  refreshContent();
});
async function loadLocal() {
  const i = S.cfg.instances.find((instance) => instance.name === $("#contentInstance").value); if (!i) return;
  const [files, tags] = await Promise.all([
    call("local_files", { name: i.name, kind: S.kind }, true).catch(() => []),
    call("file_tags_get", { name: i.name, kind: S.kind }).catch(() => ({})),
  ]);
  const filter = ($("#locFilter")?.value || "").trim().toLowerCase();
  const ul = $("#locList"); ul.innerHTML = "";
  const shown = filter ? files.filter((f) => f.name.toLowerCase().includes(filter) || (tags[f.file] || "").toLowerCase().includes(filter)) : files;
  if (!shown.length) ul.innerHTML = `<li class="muted">${files.length ? "Aucun résultat pour ce filtre." : "Rien d'installé."}</li>`;
  for (const f of shown) {
    const li = el("li", f.enabled ? "" : "off", `<span title="${esc(f.name)}">${esc(f.name)}</span><small class="muted">${fmtSize(f.size)}</small>`);
    const tag = el("input", "tag-input"); tag.placeholder = "tags…"; tag.value = tags[f.file] || ""; tag.title = "Tags personnels (séparés par des virgules)";
    tag.onchange = () => call("file_tag_set", { name: i.name, kind: S.kind, file: f.file, tags: tag.value });
    const t = el("button", "", f.enabled ? "Désactiver" : "Activer");
    t.onclick = async () => { await call("toggle_file", { name: i.name, kind: S.kind, file: f.file }); loadLocal(); };
    const d = el("button", "danger", "✕"); d.title = "Supprimer";
    d.onclick = async () => { if (confirm(`Supprimer ${f.name} ?`)) { await call("delete_file", { name: i.name, kind: S.kind, file: f.file }); loadLocal(); } };
    li.append(tag, t, d); ul.append(li);
  }
}
async function mrSearch(reset) {
  const i = S.cfg.instances.find((instance) => instance.name === $("#contentInstance").value); if (!i) return;
  if (reset) { S.mrOffset = 0; S.mrQuery = $("#mrQuery").value.trim(); $("#mrResults").innerHTML = '<p class="muted">Recherche…</p>'; }
  let r;
  try { r = S.team ? await call("team_mods", { name: i.name, query: S.mrQuery }, true) : await call("mr_search", { name: i.name, query: S.mrQuery, kind: S.kind, offset: S.mrOffset }, true); }
  catch (e) { $("#mrResults").innerHTML = `<p class="muted">${S.team ? "CurseForge" : "Modrinth"} indisponible : ${esc(e)}</p>`; return; }
  if (reset) $("#mrResults").innerHTML = "";
  for (const h of r.hits.filter((x) => !window.Shop?.isPadMod?.(x))) {
    const c = el("div", "res glass");
    c.innerHTML = `<img alt="" ${h.icon_url ? `src="${esc(h.icon_url)}"` : ""}><div><h4>${esc(h.title)}</h4><p title="${esc(h.description)}">${esc(h.description)}</p>
      <small>par ${esc(h.author)} · ${fmtNum(h.downloads)} téléchargements</small></div>`;
    const b = el("button", "primary", "Installer");
    b.onclick = async () => {
      b.disabled = true; b.textContent = "…"; setBusy(true);
      try { if (window.Shop?.guardPaid?.(h.src, h.project_id)) { b.disabled = false; return; } const f = await call(h.src === "cf" ? "cf_install" : "mr_install", { name: i.name, pid: h.project_id, kind: S.kind }); toast("Installé :\n" + f.join("\n"), "ok"); b.textContent = "Installé ✓"; loadLocal(); }
      catch { b.disabled = false; b.textContent = "Installer"; }
      finally { setBusy(false); $("#status").textContent = ""; }
    };
    c.append(b); $("#mrResults").append(c);
  }
  if (reset && !r.hits.length) $("#mrResults").innerHTML = '<p class="muted">Aucun résultat compatible avec cette instance.</p>';
  S.mrOffset += r.hits.length;
  $("#mrMore").classList.toggle("hidden", S.mrOffset >= r.total_hits);
}
function setTeam(on) { S.team = on; $("#teamGo").classList.toggle("on", on); $("#mrQuery").placeholder = on ? "Filtrer les mods de l'équipe…" : "Rechercher sur Modrinth…"; }
$("#mrGo").onclick = () => mrSearch(true);
$("#teamGo").onclick = () => {
  const on = !S.team;
  if (on && S.kind !== "mod") { S.kind = "mod"; $$("#kindTabs button").forEach((x) => x.classList.toggle("on", x.dataset.kind === "mod")); loadLocal(); }
  setTeam(on); mrSearch(true);
};
$("#mrQuery").addEventListener("keydown", (e) => e.key === "Enter" && mrSearch(true));
$("#mrMore").onclick = () => mrSearch(false);
$("#locAdd").onclick = async () => { const i = S.cfg.instances.find((instance) => instance.name === $("#contentInstance").value); if (i && (await call("add_files", { name: i.name, kind: S.kind }))) loadLocal(); };
$("#locFilter").oninput = () => loadLocal();
$("#locOpen").onclick = () => { const i = S.cfg.instances.find((instance) => instance.name === $("#contentInstance").value); if (i) call("open_folder", { name: i.name, sub: { mod: "mods", resourcepack: "resourcepacks", shader: "shaderpacks" }[S.kind] }); };
$("#locUpdate").onclick = async () => {
  const i = S.cfg.instances.find((instance) => instance.name === $("#contentInstance").value); if (!i) return; setBusy(true);
  try {
    const changes = await call("mr_update_all", { name: i.name, kind: S.kind });
    toast(changes.length ? `${changes.length} fichier(s) mis à jour :\n${changes.join("\n")}` : "Tout est déjà à jour", "ok", changes.length ? 9000 : 4000);
    loadLocal();
  }
  finally { setBusy(false); $("#status").textContent = ""; }
};

// avatar = tête du skin Microsoft (skins importés depuis le compte), à la place de la simple initiale
function paintAvatar() {
  const a = S.cfg?.account || {};
  if (a.mode !== "microsoft" || !S.avatarImg || S.avatarUuid !== (a.uuid || "").replace(/-/g, "")) return;
  for (const id of ["#avatar", "#avatar2"]) {
    const av = $(id); if (!av) continue;
    const cv = el("canvas"); cv.width = cv.height = 8; drawSkin(S.avatarImg, cv, true);
    av.textContent = ""; av.append(cv);
  }
}
async function refreshAvatar() {
  const a = S.cfg?.account || {};
  if (a.mode !== "microsoft" || !a.uuid) return;
  const uuid = a.uuid.replace(/-/g, ""), prefix = `Microsoft-${uuid}-skin-`;
  const mine = async () => (await call("skins_list", {}, true).catch(() => [])).filter((s) => s.file.startsWith(prefix));
  const show = async (list) => {
    if (!list.length) return;
    const s = list.find((x) => x.file === S.activeSkin) || list[0];
    const img = new Image();
    await new Promise((ok) => { img.onload = ok; img.onerror = ok; img.src = s.data; });
    if (!img.naturalWidth) return;
    S.avatarImg = img; S.avatarUuid = uuid; paintAvatar();
  };
  await show(await mine());
  try {
    const r = await call("mc_cosmetics_sync", {}, true);
    S.activeCape = r.active_cape || S.activeCape;
    const act = (r.skins || []).find((x) => x.active); if (act) S.activeSkin = act.file;
    await show(await mine());
    if ($("#skinGrid")?.offsetParent) loadSkins();
  } catch { /* hors-ligne ou session expirée : on garde ce qui est en local */ }
}function drawSkin(img, canvas, headOnly) {
  const g = canvas.getContext("2d"); g.imageSmoothingEnabled = false; g.clearRect(0, 0, canvas.width, canvas.height);
  const modern = img.height >= 64;
  const part = (sx, sy, w, h, dx, dy, flip) => {
    if (!flip) return g.drawImage(img, sx, sy, w, h, dx, dy, w, h);
    g.save(); g.translate(dx + w, dy); g.scale(-1, 1); g.drawImage(img, sx, sy, w, h, 0, 0, w, h); g.restore();
  };
  if (headOnly) { part(8, 8, 8, 8, 0, 0); part(40, 8, 8, 8, 0, 0); return; }
  part(8, 8, 8, 8, 4, 0); part(40, 8, 8, 8, 4, 0);          // tête + chapeau
  part(20, 20, 8, 12, 4, 8);                                // corps
  part(44, 20, 4, 12, 0, 8);                                // bras droit
  modern ? part(36, 52, 4, 12, 12, 8) : part(44, 20, 4, 12, 12, 8, true);
  part(4, 20, 4, 12, 4, 20);                                // jambe droite
  modern ? part(20, 52, 4, 12, 8, 20) : part(4, 20, 4, 12, 8, 20, true);
  if (modern) { part(20, 36, 8, 12, 4, 8); part(44, 36, 4, 12, 0, 8); part(52, 52, 4, 12, 12, 8); part(4, 36, 4, 12, 4, 20); part(4, 52, 4, 12, 8, 20); }
}
async function loadSkins() {
  const list = await call("skins_list", {}, true).catch(() => []);
  const capes = await call("capes_list", {}, true).catch(() => []);
  const grid = $("#skinGrid"); grid.innerHTML = "";
  if (!S.skin && list.length) S.skin = (list.find((s) => s.selected) || list.find((s) => s.file === S.activeSkin) || list[0]).file;
  if (!list.length) grid.innerHTML = '<p class="muted">Importe un skin (.png 64×64) pour commencer.</p>';
  for (const s of list) {
    const c = el("div", "skin" + (S.skin === s.file ? " on" : ""));
    const cv = el("canvas"); cv.width = cv.height = 8; c.append(cv, Object.assign(el("span"), { textContent: s.file }));
    const img = new Image(); img.onload = () => { drawSkin(img, cv, true); if (S.skin === s.file) showSkin(s, img); }; img.src = s.data;
    c.onclick = () => { S.skin = s.file; $$(".skin").forEach((x) => x.classList.remove("on")); c.classList.add("on"); showSkin(s, img); };
    grid.append(c);
  }
  fillCapes(capes);
}
function capePreview() {
  if ($("#capeSel").value === "solvarix:custom") return solvarixPreview();
  const cv = $("#capePrevCv"), g = cv.getContext("2d"); g.clearRect(0, 0, cv.width, cv.height);
  const cape = (S.capes || []).find((x) => x.id === $("#capeSel").value); if (!cape) return;
  const img = new Image();
  img.onload = () => { const k = img.width / 64; g.imageSmoothingEnabled = false; g.drawImage(img, k, k, 10 * k, 16 * k, 0, 0, cv.width, cv.height); };
  img.src = cape.data;
}
async function solvarixPreview() {
  const cv = $("#capePrevCv"), g = cv.getContext("2d"); g.clearRect(0, 0, cv.width, cv.height);
  try {
    const data = await call("cape_custom_data", { file: "solvarix_cape.png" }, true);
    const img = new Image();
    img.onload = () => { const k = img.width / 64; g.imageSmoothingEnabled = false; g.drawImage(img, k, k, 10 * k, 16 * k, 0, 0, cv.width, cv.height); };
    img.src = data;
  } catch { /* pas encore générée */ }
}
function fillCapes(capes) {
  S.capes = capes; const sel = $("#capeSel");
  sel.innerHTML = ""; sel.append(new Option("Aucune cape", ""));
  const sxc = S.cfg?.custom_cape || {}; const sxOn = sxc.enabled && sxc.file === "solvarix_cape.png" && !S.activeCape;
  sel.append(new Option("Cape Solvarix" + (sxOn ? "  ✔" : ""), "solvarix:custom"));
  for (const c of capes) {
    const on = c.id === S.activeCape;
    sel.append(new Option((c.alias || "Cape " + c.id.slice(0, 6)) + (on ? "  ✔" : ""), c.id));
    if (on) sel.value = c.id;
  }
  const ccNow = S.cfg?.custom_cape || {};
  if (ccNow.enabled && ccNow.file === "solvarix_cape.png" && !S.activeCape) sel.value = "solvarix:custom";
  capePreview(); ccRefresh();
}
function ccRefresh() {
  const cc = S.cfg?.custom_cape || {};
  $("#ccLab").textContent = cc.enabled && cc.file
    ? `Cape perso active : ${cc.file} — visible au prochain lancement (compte Microsoft, toutes versions).`
    : "Cape perso : aucune. Importe un .png (64x32, 46x22 ou 22x17, ou HD).";
}
const skinMsg = (t) => { $("#skinMsg").textContent = t; };
const isMs = () => S.cfg?.account?.mode === "microsoft";
$("#capeSel").onchange = capePreview;
$("#capeRefresh").onclick = async () => {
  if (!isMs()) return skinMsg("Connecte-toi avec Microsoft (Paramètres > Comptes) pour voir tes capes.");
  try {
    const r = await call("mc_cosmetics_sync");
    S.activeCape = r.active_cape || null; await loadSkins();
    skinMsg(!r.capes.length ? "Aucune cape possédée sur ce compte." : "Capes chargées. Choisis-en une puis « Appliquer la cape ».");
  } catch (e) { skinMsg(String(e)); }
};
$("#capeApply").onclick = async () => {
  if ($("#capeSel").value === "solvarix:custom") {
    try {
      await call("cape_custom_select", { file: "solvarix_cape.png" });
      S.cfg.custom_cape = { file: "solvarix_cape.png", enabled: true }; ccRefresh();
      S.activeCape = null; $("#capeSel").value = "solvarix:custom";
      if (window.Skin3D) Skin3D.setCape(await call("cape_custom_data", { file: "solvarix_cape.png" }, true));
      return skinMsg("Cape Solvarix appliquée : elle sera visible dans Minecraft au prochain lancement.");
    } catch (e) { return skinMsg(String(e)); }
  }
  if (!isMs()) return skinMsg("Connecte-toi avec Microsoft (Paramètres > Comptes) pour changer de cape.");
  const id = $("#capeSel").value; skinMsg("Application de la cape...");
  try { if (id) { await call("cape_custom_off"); S.cfg.custom_cape = { file: (S.cfg.custom_cape || {}).file || "", enabled: false }; ccRefresh(); } await call(id ? "cape_apply" : "cape_remove", id ? { id } : {}); S.activeCape = id || null; skinMsg(id ? "Cape appliquée" : "Cape retirée"); loadSkins(); }
  catch (e) { skinMsg(String(e)); }
};
$("#capeImport").onclick = async () => {
  try {
    const n = await call("cape_custom_import"); if (!n) return;
    S.cfg.custom_cape = { file: n, enabled: true }; ccRefresh();
    skinMsg("Cape importée (elle s'applique au prochain lancement de Minecraft)");
  } catch (e) { skinMsg(String(e)); }
};
$("#capeCustomOff").onclick = async () => {
  try { await call("cape_custom_off"); S.cfg.custom_cape = { file: (S.cfg.custom_cape || {}).file || "", enabled: false }; ccRefresh(); }
  catch (e) { skinMsg(String(e)); }
};
function showSkin(s, img) { drawSkin(img, $("#skinCanvas")); $("#skinName").textContent = s.file; if (s.variant) $("#skinVariant").value = s.variant; }
$("#skinImport").onclick = async () => { await call("skin_import"); loadSkins(); };
$("#skinRemove").onclick = async () => { if (!S.skin) return; await call("skin_remove", { file: S.skin }); S.skin = null; $("#skinCanvas").getContext("2d").clearRect(0, 0, 16, 32); loadSkins(); };
$("#skinApply").onclick = async () => {
  if (!S.skin) return ($("#skinMsg").textContent = "Sélectionne d'abord un skin.");
  $("#skinMsg").textContent = "Envoi du skin…";
  try { await call("skin_apply", { file: S.skin, variant: $("#skinVariant").value }); $("#skinMsg").textContent = "Skin appliqué."; }
  catch (e) { $("#skinMsg").textContent = String(e); }
};

function syncDevNav() { document.body.classList.toggle("dev-nav", !!opt("show_dev", false)); }
function resourceSharingPrefs() {
  const raw = opt("resource_sharing", {});
  const saved = raw && typeof raw === "object" && !Array.isArray(raw) ? raw : {};
  return {
    enabled: saved.enabled === true,
    ram_mb: Number.isFinite(saved.ram_mb) ? saved.ram_mb : Math.floor(S.ramAvailable * 0.1),
    cpu_percent: Number.isFinite(saved.cpu_percent) ? saved.cpu_percent : 10,
    pause_on_game: saved.pause_on_game !== false,
  };
}
async function refreshResourceInfo() {
  try {
    const resources = await call("resource_stats", {}, true);
    S.ramTotal = resources.ram_total;
    S.ramAvailable = resources.ram_available;
    S.cpuThreads = resources.cpu_threads;
    updateResourceReadouts();
  } catch (e) {
    toast(String(e), "err", 7000);
  }
}
function updateResourceReadouts(fromInput = false) {
  const prefs = resourceSharingPrefs();
  const total = Math.max(1, S.ramTotal);
  const available = Math.max(0, S.ramAvailable);
  const maxRam = Math.min(Math.floor(total * 0.25), available);
  const ramInput = $("#resourceRam");
  const ram = Math.min(Math.max(0, fromInput ? +ramInput.value : prefs.ram_mb), maxRam);
  const cpu = Math.min(30, Math.max(0, fromInput ? +$("#resourceCpu").value : prefs.cpu_percent));
  ramInput.max = String(maxRam);
  ramInput.value = String(ram);
  $("#resourceRamLabel").textContent = `${(ram / 1024).toFixed(2)} Go · ${(ram / total * 100).toFixed(1)} %`;
  $("#resourceRamInfo").textContent = `RAM actuellement disponible : ${(available / 1024).toFixed(2)} Go. Plafond du réglage : 25 % de la RAM totale (${(maxRam / 1024).toFixed(2)} Go).`;
  $("#resourceCpu").value = String(cpu);
  $("#resourceCpuLabel").textContent = `${cpu} %`;
  $("#resourceCpuInfo").textContent = `${(S.cpuThreads * cpu / 100).toFixed(1)} thread(s) environ sur ${S.cpuThreads}. Maximum : 30 %.`;
}
async function saveResourceSharing(patch) {
  const previous = S.cfg.resource_sharing;
  try {
    await setOpt("resource_sharing", { ...resourceSharingPrefs(), ...patch });
  } catch {
    if (previous === undefined) delete S.cfg.resource_sharing;
    else S.cfg.resource_sharing = previous;
  }
  renderSettings();
}
function renderSettings() {
  syncDevNav();
  $$("[data-opt]").forEach((c) => (c.checked = !!opt(c.dataset.opt, c.dataset.def === "1")));
  const sharing = resourceSharingPrefs();
  $("#resourceShareEnabled").checked = sharing.enabled;
  $("#resourceRam").disabled = !sharing.enabled;
  $("#resourceCpu").disabled = !sharing.enabled;
  $("#resourcePreset").disabled = !sharing.enabled;
  $("#resourcePauseOnGame").checked = sharing.pause_on_game;
  $("#resourcePauseOnGame").disabled = !sharing.enabled;
  updateResourceReadouts();
  $("#newsRange").value = String(opt("news_range", "365")) === "custom" ? "365" : String(opt("news_range", "365"));
  $("#dlLimit").value = opt("download_limit_kbps", 0);
  const box = $("#themes"); box.innerHTML = "";
  const cur = window.Shop?.themePalette?.(opt("theme", "minecraft")) ? opt("theme", "minecraft") : "minecraft";
  const list = [["minecraft", DEFAULT_THEME[0], DEFAULT_THEME[1]], ...(window.Shop?.ownedThemes?.() || [])];   // défaut + couleurs achetées
  for (const [k, n, c] of list) {
    const b = el("button", k === cur ? "on" : ""); b.style.background = c; b.title = n;
    b.onclick = async () => { await setOpt("theme", k); applyTheme(); renderSettings(); window.Shop?.syncEquip?.(); };
    box.append(b);
  }
  if (list.length === 1) { const p = el("p", "muted small"); p.textContent = "Achète d'autres couleurs dans la Boutique."; box.append(p); }
}
$$("[data-opt]").forEach((c) => (c.onchange = () => { setOpt(c.dataset.opt, c.checked); syncDevNav(); }));
$("#openRoot").onclick = () => call("open_dir", { which: "root" });
$("#verifyAll").onclick = async () => {
  setBusy(true); $("#progWrap").classList.add("indef");
  try {
    const [ok, failed] = await call("verify_all_files");
    toast(failed.length ? `${ok} instance(s) vérifiée(s), échec : ${failed.join(", ")}` : `${ok} instance(s) vérifiée(s) et réparée(s).`, failed.length ? "err" : "ok", 7000);
  } finally { setBusy(false); }
};
$("#dlLimit").onchange = () => setOpt("download_limit_kbps", Math.max(0, Math.round(+$("#dlLimit").value) || 0));
$("#resourceShareEnabled").onchange = (e) => saveResourceSharing({ enabled: e.target.checked });
$("#resourceRam").oninput = () => updateResourceReadouts(true);
$("#resourceRam").onchange = (e) => saveResourceSharing({ ram_mb: Math.max(0, Math.round(+e.target.value)) });
$("#resourceCpu").oninput = () => updateResourceReadouts(true);
$("#resourceCpu").onchange = (e) => saveResourceSharing({ cpu_percent: Math.min(30, Math.max(0, +e.target.value)) });
$("#resourcePauseOnGame").onchange = (e) => saveResourceSharing({ pause_on_game: e.target.checked });
$("#resourcePreset").onchange = async (e) => {
  const presets = {
    discreet: { ram_percent: 1, cpu_percent: 5 },
    balanced: { ram_percent: 6, cpu_percent: 15 },
    generous: { ram_percent: 15, cpu_percent: 30 },
  };
  const preset = presets[e.target.value];
  if (!preset) return;
  const maxRam = Math.min(Math.floor(S.ramTotal * 0.25), S.ramAvailable);
  await saveResourceSharing({
    ram_mb: Math.min(Math.floor(S.ramTotal * preset.ram_percent / 100), maxRam),
    cpu_percent: preset.cpu_percent,
  });
  e.target.value = "";
};

window.msLogin = async (add = false) => {
  const dc = await call("ms_login_start");
  $("#msCode").classList.remove("hidden"); $("#msUser").textContent = dc.user_code;
  $("#msUrl").textContent = dc.verification_uri; $("#msUrl").onclick = (e) => { e.preventDefault(); call("open_url", { url: dc.verification_uri }); };
  navigator.clipboard.writeText(dc.user_code).catch(() => {});
  call("open_url", { url: dc.verification_uri }).catch(() => {});
  $("#msLogin").disabled = true;
  try {
    const result = await call("ms_login_poll", { dc, add });
    S.cfg = result.config;
    renderAccount(); toast(`Connecté : ${S.cfg.account.username}`, "ok"); refreshAvatar();
    if (result.cosmetics) {
      S.activeCape = result.cosmetics.active_cape || null;
      $("#skinMsg").textContent = `${result.cosmetics.skins.length} skin(s) et ${result.cosmetics.capes.length} cape(s) importé(s) depuis Microsoft.`;
      await loadSkins();
    } else if (result.cosmetics_message) {
      $("#skinMsg").textContent = result.cosmetics_message;
      toast(result.cosmetics_message, "info", 6000);
    }
  } catch { /* erreur déjà affichée */ }
  finally { $("#msCode").classList.add("hidden"); $("#msLogin").disabled = false; }
};
$("#msLogin").onclick = () => window.msLogin(false);
$("#msCopy").onclick = () => navigator.clipboard.writeText($("#msUser").textContent).then(() => toast("Code copié", "ok"));
$("#msCancel").onclick = () => call("ms_login_cancel");
$("#msLogout").onclick = async () => { await call("logout"); await loadState(); };
$("#offline").onchange = async () => { await call("set_offline", { name: $("#offName").value, offline: $("#offline").checked }); await loadState(); };
$("#offSave").onclick = async () => { await call("set_offline", { name: $("#offName").value, offline: true }); await loadState(); toast("Pseudo enregistré", "ok"); };
$("#clientId").onchange = () => call("set_client_id", { id: $("#clientId").value });

// Chaque module ajoute sa page sans toucher à ce fichier :
//   Solvarix.registerPage({ id: "worlds", label: "Mondes", icon: "🌍", html: "<header>…</header>…", onShow(section) {}, init(section) {} })
const pageHooks = {};
window.Solvarix = {
  invoke, listen, call, toast, esc, el, $, $$, S, opt, setOpt, curInst, sanitize, fmtDate, fmtSize, fmtNum, goto: (p) => goto(p), log, setBusy, loadState, applyTheme: () => applyTheme(), renderSettings: () => renderSettings(),
  LOADER_NAMES,
  registerPage({ id, label, icon = "•", html = "", onShow, init, before = "settings", group = "play" }) {
    const buttons = $$("#nav button").filter((button) => button.dataset.page === id);
    let b = buttons.shift();
    buttons.forEach((duplicate) => duplicate.remove());
    if (b) {
      b.innerHTML = `<i>${icon}</i><span>${esc(label)}</span>`;
    } else {
      b = el("button"); b.dataset.page = id; b.innerHTML = `<i>${icon}</i><span>${esc(label)}</span>`;
      const section = $(`#nav .nav-group[data-nav-group="${group}"]`);
      const ref = $(`#nav button[data-page="${before}"]`);
      if (section) section.append(b);
      else if (ref) $("#nav").insertBefore(b, ref);
      else $("#nav").append(b);
    }
    const sections = $$("main .page").filter((section) => section.id === "page-" + id);
    let sec = sections.shift();
    sections.forEach((duplicate) => duplicate.remove());
    if (sec) sec.innerHTML = html;
    else { sec = el("section", "page", html); sec.id = "page-" + id; $("main").append(sec); }
    if (onShow) pageHooks[id] = () => onShow(sec);
    if (init) init(sec);
    return sec;
  },
};
const _goto = goto;
goto = function (page) { _goto(page); pageHooks[page]?.(); window.PySkin?.sync?.(page); };

document.addEventListener("keydown", (e) => {
  if (e.ctrlKey && e.key >= "1" && e.key <= "8") goto($$("#nav button")[+e.key - 1].dataset.page);
  if (e.key === "Escape") $("#modal").classList.add("hidden");
});
document.addEventListener("contextmenu", (e) => { if (!e.target.closest("input, .console, .notes")) e.preventDefault(); });
(async () => {
  const stateReady = loadState();
  loadNews(false);
  await stateReady;
  if (S.playing) setPlaying(true);
  const idle = window.requestIdleCallback || ((callback) => setTimeout(callback, 1));
  idle(() => refreshAvatar());
})();
