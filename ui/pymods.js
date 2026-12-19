/* Page Mods / Resource packs / Shaders : disposition et comportement de l'original Python
   (sources Modrinth + CurseForge, tri, recherche par URL, fiche détaillée, vérification de compatibilité,
   sélection multiple, défilement infini, liste des installés avec boutons communs). */
(() => {
  "use strict";
  const PM = { items: [], off: { mr: 0, cf: 0 }, tot: { mr: 0, cf: 0 }, done: { mr: false, cf: false }, sel: new Set(), loc: new Set(), loading: false, gen: 0, cfWarned: false, promo: [], gaps: [] };
  const TXT = {
    mod: { title: "Mods", desc: "Sources : Modrinth + CurseForge. Installés dans l'instance sélectionnée (dépendances incluses).",
      tip: "Astuce : ajoute ta propre clé API CurseForge (gratuite) dans Paramètres > Général pour éviter la limite de requêtes de la clé partagée.",
      ph: "Rechercher un mod, ou colle son URL (Modrinth / CurseForge) puis Entrée pour l'installer", pick: "Sélectionne un mod ou colle son URL.", jar: "Ajouter un .jar", upd: "mod(s) mis à jour" },
    resourcepack: { title: "Resource packs", desc: "Sources : Modrinth + CurseForge. Installés dans l'instance sélectionnée.",
      tip: "Active ensuite le pack en jeu : Options > Packs de ressources.",
      ph: "Rechercher un resource pack, ou colle son URL (Modrinth / CurseForge) puis Entrée pour l'installer", pick: "Sélectionne un élément ou colle son URL.", jar: "Ajouter un .zip", upd: "élément(s) mis à jour" },
    shader: { title: "Shaders", desc: "Sources : Modrinth + CurseForge. Installés dans l'instance sélectionnée.",
      tip: "Pour utiliser des shaders, installe Iris (avec Sodium) depuis l'onglet Mods, puis active le pack dans Options vidéo > Packs de shaders.",
      ph: "Rechercher un shader, ou colle son URL (Modrinth / CurseForge) puis Entrée pour l'installer", pick: "Sélectionne un élément ou colle son URL.", jar: "Ajouter un .zip", upd: "élément(s) mis à jour" },
  };
  const inst = () => S.cfg?.instances.find((i) => i.name === $("#contentInstance").value) || null;
  const nf = (n) => Number(n || 0).toLocaleString("fr-FR");
  const keyOf = (h) => `${h.src || "mr"}:${h.project_id}`;
  const looksUrl = (q) => /^https?:\/\//i.test(q) || /^(www\.)?(modrinth|curseforge)\.com\//i.test(q);

  function applyTexts() {
    const t = TXT[S.kind] || TXT.mod;
    $("#pmTitle").textContent = t.title;
    $("#pmDesc").textContent = t.desc;
    $("#pmTip").textContent = t.tip;
    $("#mrQuery").placeholder = S.team ? "Filtrer les mods de l'équipe…" : t.ph;
    $("#locAdd").textContent = t.jar;
    $("#mrCompat").classList.toggle("hidden", S.kind !== "mod");
    $("#mrSource").disabled = !!S.team;
  }

  const cfMsg = (e) => {
    const s = String(e);
    if (/429|limite|too many/i.test(s)) return "Limite de requêtes CurseForge atteinte : ajoute ta propre clé API gratuite dans Paramètres > Général (console.curseforge.com).";
    if (/401|403|refus|forbidden/i.test(s)) return "Clé API CurseForge refusée (Paramètres > Général).";
    return "CurseForge indisponible : " + s;
  };
  const norm = (h, src) => ({ ...h, src: h.src || src, upd: h.upd || h.date_modified || "", cre: h.cre || h.date_created || "" });
  function sorted(list) {
    const [f, d] = $("#mrSort").value.split("_"); const k = f === "pop" ? "downloads" : f;
    const m = d === "asc" ? 1 : -1;
    return [...list].sort((a, b) => k === "downloads" ? m * ((a.downloads || 0) - (b.downloads || 0)) : m * String(a[k] || "").localeCompare(String(b[k] || "")));
  }
  // Promotion : un mod de Bartaci (CurseForge, nouveaux détectés automatiquement) toutes les 5 à 20 lignes de la liste des mods
  const gap = (n) => (PM.gaps[n] ??= 5 + Math.floor(Math.random() * 16));
  function withPromo(list) {
    if (S.team || S.kind !== "mod" || !PM.promo.length) return list;
    const pk = new Set(PM.promo.map(keyOf)), pool = [...PM.promo], out = [];
    let n = 0, g = 0;
    for (const h of list) {
      if (pk.has(keyOf(h))) continue;
      out.push(h);
      if (++n >= gap(g) && pool.length) { out.push({ ...pool.shift(), promo: true }); n = 0; g++; }
    }
    return out;
  }
  async function loadPromo(i, q, gen) {
    if (S.team || S.kind !== "mod") return;
    const r = await call("team_mods", { name: i.name, query: q }, true).catch(() => null);
    if (!r || gen !== PM.gen) return;
    PM.promo = [...r.hits.map((h) => norm(h, "cf"))].sort(() => Math.random() - 0.5);
    if (PM.items.length) render();
  }
  function render() {
    const box = $("#mrResults"); box.innerHTML = "";
    for (const h of withPromo(sorted(PM.items))) {
      const k = keyOf(h);
      const c = el("div", "res pmres" + (PM.sel.has(k) ? " sel" : ""));
      const cats = (h.display_categories || []).join(", ");
      c.innerHTML = `<img alt="" ${h.icon_url ? `src="${esc(h.icon_url)}"` : ""}><div><h4>${esc(h.title)}${h.author ? ` <span class="muted">— ${esc(h.author)}</span>` : ""}</h4>
        <p title="${esc(h.description)}">${esc(h.description)}</p><small>⬇ ${nf(h.downloads)}${cats ? " · " + esc(cats) : ""} · ${h.src === "cf" ? "CurseForge" : "Modrinth"}</small></div>`;
      c.onclick = () => { PM.sel.has(k) ? PM.sel.delete(k) : PM.sel.add(k); c.classList.toggle("sel", PM.sel.has(k)); };
      box.append(c);
    }
  }
  function count(i) {
    const tot = PM.tot.mr + PM.tot.cf;
    const more = !(PM.done.mr && PM.done.cf);
    $("#mrCount").textContent = `${PM.items.length} résultat(s) pour ${i.mc_version}` + (tot > PM.items.length ? ` · ~${tot} disponibles${more ? " (défile pour en voir plus)" : ""}` : "")
      + (S.kind === "mod" && !S.team ? " · astuce : ajoute ta propre clé CurseForge (Paramètres > Général)" : "");
  }
  window.mrSearch = async function (reset) {
    const i = inst(); if (!i) return;
    const q = $("#mrQuery").value.trim();
    if (reset && q && looksUrl(q)) return fromUrl(q, i);
    if (PM.loading && !reset) return;
    if (reset) {
      PM.gen++; PM.items = []; PM.off = { mr: 0, cf: 0 }; PM.tot = { mr: 0, cf: 0 }; PM.done = { mr: false, cf: false }; PM.sel.clear(); PM.cfWarned = false; PM.promo = []; PM.gaps = [];
      S.mrQuery = q; $("#mrResults").innerHTML = '<p class="muted">Recherche…</p>'; $("#mrCount").textContent = "";
      loadPromo(i, q, PM.gen);
    }
    const gen = PM.gen; PM.loading = true;
    try {
      if (S.team) {
        const r = await call("team_mods", { name: i.name, query: S.mrQuery }, true).catch((e) => { $("#mrResults").innerHTML = `<p class="muted">${esc(cfMsg(e))}</p>`; return null; });
        if (!r || gen !== PM.gen) return;
        PM.items = r.hits.filter((h) => !window.Shop?.isPadMod?.(h)).map((h) => norm(h, "cf")); PM.tot = { mr: 0, cf: r.total_hits }; PM.done = { mr: true, cf: true };
      } else {
        const both = $("#mrSource").value === "both", jobs = [];
        if (!PM.done.mr) jobs.push(call("mr_search", { name: i.name, query: S.mrQuery, kind: S.kind, offset: PM.off.mr }, true).then((r) => ["mr", r]).catch((e) => ["mr", null, e]));
        if (both && !PM.done.cf) jobs.push(call("cf_search", { name: i.name, query: S.mrQuery, kind: S.kind, offset: PM.off.cf }, true).then((r) => ["cf", r]).catch((e) => ["cf", null, e]));
        const res = await Promise.all(jobs);
        if (gen !== PM.gen) return;
        for (const [s, r, e] of res) {
          if (!r) { PM.done[s] = true; if (s === "cf" && !PM.cfWarned) { PM.cfWarned = true; toast(cfMsg(e), "err", 7000); } if (s === "mr" && !res.some((x) => x[1])) { $("#mrResults").innerHTML = `<p class="muted">Modrinth indisponible : ${esc(e)}</p>`; } continue; }
          PM.items.push(...r.hits.filter((h) => !window.Shop?.isPadMod?.(h)).map((h) => norm(h, s))); PM.off[s] += r.hits.length; PM.tot[s] = r.total_hits || 0;
          if (PM.off[s] >= PM.tot[s] || !r.hits.length) PM.done[s] = true;
        }
        if (!both) PM.done.cf = true;
      }
      if (!PM.items.length) $("#mrResults").innerHTML = '<p class="muted">Aucun résultat compatible avec cette instance.</p>';
      else render();
      count(i);
    } finally { if (gen === PM.gen) PM.loading = false; }
  };
  $("#mrResults").addEventListener("scroll", (e) => {
    const b = e.target;
    if (b.scrollTop + b.clientHeight >= b.scrollHeight - 60 && !PM.loading && !(PM.done.mr && PM.done.cf) && !S.team) window.mrSearch(false);
  });
  $("#mrSort").onchange = () => { render(); };
  $("#mrSource").onchange = () => window.mrSearch(true);
  window.setTeam = (on) => { S.team = on; $("#teamGo").classList.toggle("on", on); applyTexts(); };
  const _refresh = window.refreshContent;
  window.refreshContent = async function () { applyTexts(); return _refresh.apply(this, arguments); };
  $("#kindTabs").addEventListener("click", () => { PM.loc.clear(); setTimeout(applyTexts, 0); });

  async function installOne(i, src, pid) {
    if (window.Shop?.guardPaid?.(src, pid)) throw new Error("Controllable : déblocage de la Boutique");
    return call(src === "cf" ? "cf_install" : "mr_install", { name: i.name, pid: src === "cf" ? Number(pid) : String(pid), kind: S.kind });
  }
  $("#mrInstallSel").onclick = async () => {
    const i = inst(); if (!i) return;
    const hs = PM.items.filter((h) => PM.sel.has(keyOf(h)));
    if (!hs.length) return toast((TXT[S.kind] || TXT.mod).pick, "info");
    setBusy(true); const done = [];
    try { for (const h of hs) { try { done.push(...(await installOne(i, h.src, h.project_id))); } catch { /* l'erreur est déjà affichée par call() */ } } }
    finally { setBusy(false); $("#status").textContent = ""; }
    if (done.length) toast("Installé :\n" + [...new Set(done)].join("\n"), "ok");
    PM.sel.clear(); render(); loadLocal();
  };
  async function fromUrl(q, i) {
    if (window.Shop?.guardPaid?.("", 0, q)) return;
    const p = await call("mod_parse_url", { url: q }, true);
    if (!p) return toast("URL non reconnue (Modrinth, CurseForge ou lien .zip).", "err");
    if (p.kind !== "jar" && p.type && p.type !== S.kind) return toast("Ce lien ne correspond pas à cette section (utilise l'onglet correspondant).", "err");
    setBusy(true); $("#status").textContent = "Import en cours...";
    try { const f = await call("mod_from_url", { name: i.name, url: q, kind: S.kind }); toast("Installé :\n" + f.join("\n"), "ok"); $("#mrQuery").value = ""; loadLocal(); }
    finally { setBusy(false); $("#status").textContent = ""; }
  }

  function modal(html) {
    document.querySelector(".pmov")?.remove();
    const ov = el("div", "pmov", `<div class="pmbox glass"><button class="pmx" title="Fermer">✕</button>${html}</div>`);
    ov.onclick = (e) => { if (e.target === ov || e.target.classList.contains("pmx")) ov.remove(); };
    document.body.append(ov); return ov;
  }
  const plain = (s, fmt) => {
    let t = String(s || "");
    if (fmt !== "md" || /<\/?[a-z][\s\S]*>/i.test(t)) t = new DOMParser().parseFromString(t, "text/html").body.textContent || "";
    t = t.replace(/!\[[^\]]*\]\([^)]*\)/g, "").replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/^#+\s*/gm, "").replace(/\n{3,}/g, "\n\n").trim();
    return t.length > 3000 ? t.slice(0, 3000) + "…" : t;
  };
  $("#mrDetail").onclick = async () => {
    const i = inst(); if (!i) return;
    const q = $("#mrQuery").value.trim(); let src, id, kind = S.kind;
    if (q && looksUrl(q)) {
      const p = await call("mod_parse_url", { url: q }, true);
      if (!p) return toast("URL non reconnue (Modrinth, CurseForge ou lien .zip).", "err");
      if (p.kind === "jar") return toast("Pas de fiche pour ce lien : colle une URL Modrinth ou CurseForge.", "err");
      if (p.type && p.type !== S.kind) return toast("Ce lien ne correspond pas à cette section (utilise l'onglet correspondant).", "err");
      src = p.kind; id = p.slug;
    } else {
      const h = PM.items.filter((x) => PM.sel.has(keyOf(x))).pop();
      if (!h) return toast((TXT[S.kind] || TXT.mod).pick, "info");
      src = h.src; id = String(h.project_id);
    }
    const ov = modal('<p class="muted">Chargement de la fiche...</p>');
    let d; try { d = await call("mod_detail", { name: i.name, src, id, kind }, true); } catch (e) { ov.remove(); return toast(String(e), "err"); }
    const list = (a) => (Array.isArray(a) ? a.slice(0, 14).join(", ") + (a.length > 14 ? "…" : "") : "");
    const vers = (d.versions || []).map((v) => `<tr><td>${esc(v.name)}</td><td>${esc(list(v.mc))}</td><td>${esc(list(v.loaders))}</td><td>${esc(v.date || "")}</td></tr>`).join("");
    const links = Object.entries(d.links || {}).map(([k, u]) => `<a href="#" data-u="${esc(u)}">${esc(k)}</a>`).join(" · ");
    ov.querySelector(".pmbox").innerHTML = `<button class="pmx" title="Fermer">✕</button>
      <div class="pmhead">${d.icon_url ? `<img src="${esc(d.icon_url)}" alt="">` : ""}<div><h3>${esc(d.title)}</h3><div class="muted small">par ${esc(d.author || "?")} · ⬇ ${nf(d.downloads)}${d.followers ? " · ♥ " + nf(d.followers) : ""} · ${src === "cf" ? "CurseForge" : "Modrinth"}${d.updated ? " · maj " + esc(d.updated) : ""}</div>
      <div class="${d.compatible ? "ok" : "bad"} small">${d.compatible ? "Compatible avec " : "Pas de version pour "}${esc(i.mc_version)} (${esc(LOADER_NAMES[i.loader] || i.loader)})</div></div></div>
      <p>${esc(d.summary || "")}</p>
      <div class="muted small">${d.categories ? "Catégories : " + esc(list(d.categories)) + "<br>" : ""}${d.loaders ? "Loaders : " + esc(list(d.loaders)) + "<br>" : ""}${d.game_versions ? "Versions : " + esc(list(d.game_versions)) + "<br>" : ""}${d.license ? "Licence : " + esc(d.license) + "<br>" : ""}${links}</div>
      ${vers ? `<table class="pmver"><tr><th>Version</th><th>Minecraft</th><th>Loaders</th><th>Date</th></tr>${vers}</table>` : ""}
      <pre class="pmbody">${esc(plain(d.body, d.body_fmt))}</pre>
      <div class="btns end"><button data-a="page">Ouvrir la page</button><button class="primary" data-a="inst">⬇ Installer dans l'instance</button></div>`;
    ov.querySelectorAll("a[data-u]").forEach((a) => (a.onclick = (e) => { e.preventDefault(); call("open_url", { url: a.dataset.u }); }));
    ov.querySelector('[data-a="page"]').onclick = () => d.page && call("open_url", { url: d.page });
    ov.querySelector('[data-a="inst"]').onclick = async (e) => {
      e.target.disabled = true; setBusy(true);
      try { const f = await installOne(i, src, d.id); toast("Installé :\n" + f.join("\n"), "ok"); loadLocal(); ov.remove(); }
      catch { e.target.disabled = false; }
      finally { setBusy(false); $("#status").textContent = ""; }
    };
  };

  $("#mrCompat").onclick = async () => {
    const i = inst(); if (!i) return;
    setBusy(true); $("#status").textContent = "Recherche de mises à jour...";
    try {
      const r = await call("mods_check", { name: i.name });
      const rep = r.report || {};
      if (!rep.checked && !(rep.updated || []).length && !(rep.disabled || []).length) return toast("Aucun mod à vérifier.", "info");
      const sec = (t, a) => (a && a.length ? `<h4>${t}</h4><ul>${a.map((x) => `<li>${esc(x)}</li>`).join("")}</ul>` : "");
      modal(`<h3>Compatibilité des mods</h3><p class="muted small">${esc(r.text || "")}</p>${sec("Mis à jour", rep.updated)}${sec("Désactivés (aucune version compatible)", rep.disabled)}${sec("Réactivés", rep.enabled)}${sec("Dépendances ajoutées", rep.deps)}${sec("Inconnus", rep.unknown)}${sec("Erreurs", rep.errors)}`);
      loadLocal();
    } finally { setBusy(false); $("#status").textContent = ""; }
  };

  window.loadLocal = async function () {
    const i = inst(); if (!i) return;
    const [files, tags] = await Promise.all([
      call("local_files", { name: i.name, kind: S.kind }, true).catch(() => []),
      call("file_tags_get", { name: i.name, kind: S.kind }).catch(() => ({})),
    ]);
    const f0 = ($("#locFilter")?.value || "").trim().toLowerCase();
    const shown = f0 ? files.filter((f) => f.name.toLowerCase().includes(f0) || (tags[f.file] || "").toLowerCase().includes(f0)) : files;
    $("#locCount").textContent = `Installés ${files.length}`;
    const ul = $("#locList"); ul.innerHTML = "";
    if (!shown.length) ul.innerHTML = `<li class="muted">${files.length ? "Aucun résultat pour ce filtre." : "Rien d'installé."}</li>`;
    const rows = new Map();
    for (const f of shown) {
      const li = el("li", (f.enabled ? "" : "off ") + (PM.loc.has(f.file) ? "sel" : ""), `<img class="pmic" alt="" hidden><span class="pmnm" title="${esc(f.name)}">${f.enabled ? "✔" : "✘"} ${esc(f.name)}</span><small class="muted">${fmtSize(f.size)}</small>`);
      const tag = el("input", "tag-input"); tag.placeholder = "tags…"; tag.value = tags[f.file] || ""; tag.title = "Tags personnels (séparés par des virgules)";
      tag.onclick = (e) => e.stopPropagation();
      tag.onchange = () => call("file_tag_set", { name: i.name, kind: S.kind, file: f.file, tags: tag.value });
      li.append(tag);
      li.onclick = () => { PM.loc.has(f.file) ? PM.loc.delete(f.file) : PM.loc.add(f.file); li.classList.toggle("sel", PM.loc.has(f.file)); };
      rows.set(f.file.replace(/\.disabled$/, ""), { li, f }); ul.append(li);
    }
    try {
      const info = await call("mods_info", { name: i.name, kind: S.kind }, true);
      if (inst()?.name !== i.name) return;
      for (const [k, { li, f }] of rows) {
        const m = info[k]; if (!m) continue;
        li.querySelector(".pmnm").textContent = `${f.enabled ? "✔" : "✘"} ${m.title || f.name}${m.version ? "  ·  " + m.version : ""}`;
        if (m.icon) { const im = li.querySelector(".pmic"); im.src = m.icon; im.hidden = false; }
      }
    } catch { /* hors ligne : on garde les noms de fichiers */ }
  };
  $("#locFilter").oninput = () => window.loadLocal();
  $("#locCount").onclick = () => window.loadLocal();
  const selFiles = () => { if (!PM.loc.size) { toast("Sélectionne un élément dans la liste.", "info"); return null; } return [...PM.loc]; };
  $("#locToggle").onclick = async () => {
    const i = inst(), fs = i && selFiles(); if (!fs) return;
    for (const file of fs) await call("toggle_file", { name: i.name, kind: S.kind, file });
    PM.loc.clear(); window.loadLocal();
  };
  $("#locDelete").onclick = async () => {
    const i = inst(), fs = i && selFiles(); if (!fs) return;
    if (!confirm(`Supprimer ${fs.length} élément(s) ?`)) return;
    for (const file of fs) await call("delete_file", { name: i.name, kind: S.kind, file });
    PM.loc.clear(); window.loadLocal();
  };
  $("#locUpdate").onclick = async () => {
    const i = inst(); if (!i) return; setBusy(true); $("#status").textContent = "Recherche de mises à jour...";
    try {
      const ch = await call("mr_update_all", { name: i.name, kind: S.kind });
      let cf = 0; try { cf = await call("cf_update_all", { name: i.name, kind: S.kind }, true); } catch { /* clé CurseForge absente ou limite atteinte */ }
      const n = ch.length + (Number(cf) || 0);
      toast(n ? `${n} ${(TXT[S.kind] || TXT.mod).upd}${ch.length ? " :\n" + ch.join("\n") : ""}` : "Rien à mettre à jour.", "ok", n ? 9000 : 4000);
      window.loadLocal();
    } finally { setBusy(false); $("#status").textContent = ""; }
  };
  document.addEventListener("keydown", (e) => { if (e.key === "Escape") document.querySelector(".pmov")?.remove(); });
  applyTexts();
})();
