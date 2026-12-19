(() => {
    const { registerPage, call, toast, esc, S, goto, loadState } = window.Solvarix;
    const empty = (message) => `<p class="muted">${esc(message)}</p>`;

  const worlds = registerPage({
    id: "worlds", label: "Mondes", icon: "▰",
    html: `<header><div><h2>Mondes</h2></div></header><p class="muted">Sauvegarde, restaure, copie ou importe les mondes de ton instance. Chaque suppression garde d'abord une sauvegarde.</p><p class="ok small" id="worldInstLab"></p><div class="tools worldtools"><button id="worldRefresh">Actualiser ↻</button><button id="worldDir">Ouvrir le dossier des mondes</button><button id="worldImport">Importer un monde (.zip)</button><select id="worldInst" hidden></select></div><div class="worldrows" id="worldList"></div>`,
    onShow: async (section) => {
      const select = section.querySelector("#worldInst");
      select.innerHTML = "";
      for (const i of S.cfg.instances) select.add(new Option(`${i.name} — ${i.mc_version}`, i.name));
      select.value = S.cfg.last || S.cfg.instances[0]?.name || "";
      await showWorlds();
    },
  });
  async function showWorlds() {
    const name = worlds.querySelector("#worldInst").value;
    const list = worlds.querySelector("#worldList");
    const cur = S.cfg.instances.find((x) => x.name === name);
    worlds.querySelector("#worldInstLab").textContent = cur ? `Instance : ${cur.name} · ${cur.mc_version} ${cur.loader || ""}` : "";
    const fmtDT = (s) => { const d = new Date(s * 1000), p = (n) => String(n).padStart(2, "0"); return `${p(d.getDate())}/${p(d.getMonth() + 1)}/${d.getFullYear()} ${p(d.getHours())}:${p(d.getMinutes())}`; };
    if (!name) { list.innerHTML = empty("Crée une instance pour afficher ses mondes."); return; }
    list.innerHTML = empty("Chargement des mondes…");
    const [items, sizes] = await Promise.all([call("worlds_list", { name }), call("worlds_sizes", { name })]);
    list.innerHTML = items.length ? "" : empty("Aucun monde trouvé dans cette instance.");
    for (const world of items) {
      const card = document.createElement("article");
      card.className = "glass panel world-card";
      const icon = world.icon ? `<img class="world-icon" src="${world.icon}" alt="">` : `<div class="world-icon world-placeholder">▰</div>`;
      card.innerHTML = `${icon}<div class="world-info"><h3>${esc(world.name)}</h3><p class="muted">${esc(fmtSize(sizes[world.name] || 0))} · ${esc(fmtDT(world.mtime))}</p><div class="tools"><button class="primary" data-action="play">Rejoindre</button><button data-action="open">Ouvrir</button><button data-action="backup">Sauvegarder</button><button data-action="backups">Restaurer ▾</button><button data-action="duplicate">Dupliquer</button><button class="danger" data-action="delete">Supprimer</button></div><div class="backup-list hidden"></div></div>`;
      card.querySelectorAll("button").forEach((button) => button.onclick = async () => {
        const action = button.dataset.action;
        if (action === "delete" && !confirm(`Supprimer « ${world.name} » ? Une sauvegarde sera créée avant suppression.`)) return;
        if (action === "play") {
          S.quickWorld = world.name;
          document.querySelector("#instSel").value = name;
          goto("home");
          document.querySelector("#playBtn").click();
          return;
        }
        if (action === "backups") { await showWorldBackups(card, name, world.name); return; }
        const commands = { open: "world_open", backup: "world_backup", duplicate: "world_duplicate", delete: "world_delete" };
        const result = await call(commands[action], { name, world: world.name });
        if (action === "backup") toast(`Sauvegarde créée : ${result}`, "ok");
        if (action === "duplicate") toast(`Monde dupliqué : ${result}`, "ok");
        if (action === "delete") toast(`Monde supprimé. Sauvegarde : ${result}`, "ok");
        if (action !== "open") await showWorlds();
      });
      list.append(card);
    }
  }
  async function showWorldBackups(card, name, world) {
    const box = card.querySelector(".backup-list");
    const open = !box.classList.contains("hidden");
    box.classList.toggle("hidden");
    if (open) return;
    box.innerHTML = empty("Chargement des sauvegardes…");
    const backups = await call("world_backups", { world });
    if (!backups.length) { box.innerHTML = empty("Aucune sauvegarde pour ce monde."); return; }
    box.innerHTML = "";
    for (const b of backups) {
      const row = document.createElement("div");
      row.className = "backup-row";
      row.innerHTML = `<span>${esc(new Date(b.mtime * 1000).toLocaleString())} · ${esc(fmtSize(b.size))}</span><button data-action="restore">Restaurer</button>`;
      row.querySelector("button").onclick = async () => {
        if (!confirm("Restaurer cette sauvegarde ? Elle sera ajoutée comme un nouveau monde, sans toucher à l'actuel.")) return;
        const result = await call("world_restore", { name, world, file: b.file });
        toast(`Monde restauré : ${result}`, "ok");
        await showWorlds();
      };
      box.append(row);
    }
  }
  worlds.querySelector("#worldInst").onchange = showWorlds;
  worlds.querySelector("#worldRefresh").onclick = showWorlds;
  worlds.querySelector("#worldDir").onclick = () => call("open_folder", { name: worlds.querySelector("#worldInst").value, sub: "saves" });
  worlds.querySelector("#worldImport").onclick = async () => {
    const name = worlds.querySelector("#worldInst").value;
    if (!name) return toast("Crée d'abord une instance.", "err");
    const imported = await call("world_import", { name });
    if (imported.length) toast(`${imported.length} monde(s) importé(s).`, "ok");
    await showWorlds();
  };

  const modpacks = registerPage({
    id: "modpacks", label: "Modpacks", icon: "▦",
    html: `<header><div><h2>Modpacks</h2><p class="muted">Installe un serveur moddé en un clic : mods, loader et adresse sont réglés automatiquement.</p></div><button id="mpImport">Importer un .mrpack</button></header><div class="search"><input id="mpQuery" placeholder="Rechercher un modpack sur Modrinth…"><button class="primary" id="mpGo">Rechercher</button></div><div class="results" id="mpResults"></div><button id="mpMore" class="more hidden">Plus de résultats</button><h3 class="cap">Mes serveurs moddés</h3><div class="cards row" id="mpList"></div>`,
    onShow: async () => { await showMpList(); if (!modpacks.querySelector("#mpResults").childElementCount) mpSearch(true); },
  });
  let mpOffset = 0, mpQuery = "";
  async function mpSearch(reset) {
    if (reset) { mpOffset = 0; mpQuery = modpacks.querySelector("#mpQuery").value.trim(); modpacks.querySelector("#mpResults").innerHTML = '<p class="muted">Recherche…</p>'; }
    let r;
    try { r = await call("mp_search", { query: mpQuery, offset: mpOffset }); }
    catch (e) { modpacks.querySelector("#mpResults").innerHTML = `<p class="muted">Modrinth indisponible : ${esc(e)}</p>`; return; }
    if (reset) modpacks.querySelector("#mpResults").innerHTML = "";
    const root = modpacks.querySelector("#mpResults");
    for (const h of r.hits) {
      const c = el("div", "res glass");
      c.innerHTML = `<img alt="" ${h.icon_url ? `src="${esc(h.icon_url)}"` : ""}><div><h4>${esc(h.title)}</h4><p title="${esc(h.description)}">${esc(h.description)}</p><small>par ${esc(h.author)} · ${fmtNum(h.downloads)} téléchargements</small></div>`;
      const b = el("button", "primary", "Installer");
      b.onclick = async () => {
        b.disabled = true; b.textContent = "…"; setBusy(true);
        try {
          const r = await call("mp_install", { projectId: h.project_id, title: h.title });
          toast(`Installé : ${r.name} (${r.loader} ${r.mc})${r.server ? ` · serveur : ${r.server}` : ""}`, "ok", 8000);
          await loadState(); await showMpList(); b.textContent = "Installé";
        } catch (e) { toast(String(e), "err", 8000); b.disabled = false; b.textContent = "Installer"; }
        finally { setBusy(false); }
      };
      c.append(b); root.append(c);
    }
    mpOffset += r.hits.length;
    modpacks.querySelector("#mpMore").classList.toggle("hidden", mpOffset >= r.total_hits);
  }
  modpacks.querySelector("#mpGo").onclick = () => mpSearch(true);
  modpacks.querySelector("#mpQuery").addEventListener("keydown", (e) => e.key === "Enter" && mpSearch(true));
  modpacks.querySelector("#mpMore").onclick = () => mpSearch(false);
  modpacks.querySelector("#mpImport").onclick = async () => {
    setBusy(true);
    try {
      const r = await call("mp_import");
      if (r) { toast(`Installé : ${r.name} (${r.loader} ${r.mc})${r.server ? ` · serveur : ${r.server}` : ""}`, "ok", 8000); await loadState(); await showMpList(); }
    } catch (e) { toast(String(e), "err", 8000); }
    finally { setBusy(false); }
  };
  async function showMpList() {
    const list = modpacks.querySelector("#mpList");
    const items = await call("mp_list");
    list.innerHTML = items.length ? "" : empty("Aucun serveur moddé installé pour le moment.");
    for (const p of items) {
      const card = document.createElement("article");
      card.className = "glass panel";
      card.innerHTML = `<h3>${esc(p.pack)}</h3><p class="muted">${esc(p.loader)} ${esc(p.mc)}${p.server ? ` · ${esc(p.server)}` : ""}</p><div class="tools"><button class="primary" data-action="play">Jouer</button></div>`;
      card.querySelector("button").onclick = () => {
        document.querySelector("#instSel").value = p.name;
        goto("home");
        document.querySelector("#playBtn").click();
      };
      list.append(card);
    }
  }

  const servers = registerPage({
    id: "servers", label: "Serveurs", icon: "◎",
    html: `<header><div><h2>Serveurs</h2><p class="muted">Enregistre tes serveurs et lance Minecraft directement dessus.</p></div><button id="serverRefresh">Actualiser</button></header><form class="tools server-add"><input id="serverAddr" placeholder="play.exemple.fr[:25565]" maxlength="255" required><button class="primary">Ajouter un serveur</button></form><div class="cards row" id="serverList"></div>`,
    onShow: showServers,
  });
  async function showServers() {
    const list = servers.querySelector("#serverList");
    list.innerHTML = empty("Chargement des serveurs…");
    const saved = await call("srv_list");
    if (!saved.length) { list.innerHTML = empty("Aucun serveur enregistré. Ajoute une adresse ci-dessus."); return; }
    list.innerHTML = "";
    for (const server of saved) {
      const card = document.createElement("article");
      card.className = "glass panel server-card";
      card.innerHTML = `<div class="server-status muted">Vérification…</div><h3>${esc(server.name || server.addr)}</h3><p>${esc(server.addr)}</p><p class="muted" data-status>Vérification du serveur…</p><div class="tools"><select aria-label="Instance Minecraft"></select><button class="primary" data-action="play">Jouer</button><button data-action="add">Ajouter au jeu</button><button class="danger" data-action="remove">Retirer</button></div>`;
      const select = card.querySelector("select");
      for (const i of S.cfg.instances) select.add(new Option(`${i.name} — ${i.mc_version}`, i.name));
      select.value = S.cfg.last || S.cfg.instances[0]?.name || "";
      card.querySelector('[data-action="play"]').onclick = async () => {
        if (!select.value) return toast("Crée d'abord une instance.", "err");
        await call("update_instance", { name: select.value, patch: { server: server.addr } });
        await loadState();
        document.querySelector("#instSel").value = select.value;
        goto("home");
        document.querySelector("#playBtn").click();
      };
      card.querySelector('[data-action="add"]').onclick = async () => {
        if (!select.value) return toast("Crée d'abord une instance.", "err");
        await call("srv_to_game", { name: select.value, addr: server.addr, label: server.name || server.addr });
        toast("Serveur ajouté à la liste Multijoueur de l'instance.", "ok");
      };
      card.querySelector('[data-action="remove"]').onclick = async () => {
        await call("srv_remove", { addr: server.addr });
        await showServers();
      };
      list.append(card);
      call("srv_ping", { addr: server.addr }).then((status) => {
        card.querySelector(".server-status").textContent = status.online ? `En ligne · ${status.ping} ms` : "Hors ligne";
        card.querySelector("[data-status]").textContent = status.online
          ? `${status.players}/${status.max} joueurs · ${status.version}${status.motd ? ` · ${status.motd}` : ""}`
          : status.err || "Serveur injoignable";
      });
    }
  }
  servers.querySelector("#serverRefresh").onclick = showServers;
  servers.querySelector("form").onsubmit = async (event) => {
    event.preventDefault();
    const address = servers.querySelector("#serverAddr").value.trim();
    await call("srv_add", { addr: address });
    servers.querySelector("#serverAddr").value = "";
    await showServers();
  };

  let shotObserver;
  let shotUrls = [];
  const screenshots = registerPage({
    id: "screenshots", label: "Captures", icon: "▧",
    html: `<header><div><h2>Captures</h2></div></header><p class="muted">Toutes tes captures d'écran (F2 en jeu) au même endroit. Double-clic pour agrandir.</p><p class="ok small" id="shotInstLab"></p><div class="tools worldtools"><button id="shotRefresh">Actualiser ↻</button><button id="shotDir">Ouvrir le dossier</button><span class="muted small" id="shotCount"></span></div><div id="shotGroups"></div><div class="tools shotbar"><button id="shotZoom">Agrandir</button><button id="shotCopy">Copier l'image</button><button id="shotShow">Afficher dans le dossier</button><button id="shotDel">Supprimer</button></div>`,
    onShow: showScreenshots,
  });
  function screenshotStoreKey(instance) {
    const path = instance.gamedir || (S.cfg.shared === false ? `@instance:${instance.name}` : "@shared-minecraft");
    return path.replace(/[\\/]+$/, "").toLowerCase();
  }
  let selShot = null;
  async function showScreenshots() {
    selShot = null;
    const curInst = S.cfg.instances.find((x) => x.name === S.cfg.last) || S.cfg.instances[0];
    screenshots.querySelector("#shotInstLab").textContent = curInst ? `Instance : ${curInst.name} · ${curInst.mc_version} ${curInst.loader || ""}` : "";
    shotObserver?.disconnect();
    shotUrls.forEach(URL.revokeObjectURL);
    shotUrls = [];
    const root = screenshots.querySelector("#shotGroups");
    if (!S.cfg.instances.length) { root.innerHTML = empty("Crée une instance pour afficher ses captures."); return; }
    root.innerHTML = empty("Chargement des captures…");
    const stores = new Map();
    for (const instance of S.cfg.instances) {
      const key = screenshotStoreKey(instance);
      if (!stores.has(key)) stores.set(key, instance);
    }
    const results = await Promise.all([...stores.values()].map(async (instance) => {
      const [items, worlds] = await Promise.all([
        call("shots_list", { name: instance.name }),
        call("worlds_list", { name: instance.name }),
      ]);
      return { instance, items, worlds };
    }));
    const items = results.flatMap(({ instance, items }) => items.map((shot) => ({ ...shot, instanceName: instance.name })));
    screenshots.querySelector("#shotCount").textContent = items.length ? `${items.length} capture(s)` : "Aucune capture pour l'instant.";
    if (!items.length) { root.innerHTML = ""; return; }
    const worldNames = [...new Set(results.flatMap(({ worlds }) => worlds.map((world) => world.name)))].sort((a, b) => a.localeCompare(b));
    const groups = new Map();
    for (const shot of items) {
      const key = shot.group || "Non classées";
      if (!groups.has(key)) groups.set(key, []);
      groups.get(key).push(shot);
    }
    root.innerHTML = "";
    const shotsByIndex = new Map();
    let shotIndex = 0;
    for (const [group, shots] of groups) {
      const section = document.createElement("section");
      section.className = "shot-group";
      section.innerHTML = `<h3>${esc(group)} <small class="muted">(${shots.length})</small></h3><div class="cards shot-grid"></div>`;
      const grid = section.querySelector(".shot-grid");
      for (const shot of shots) {
        const index = String(shotIndex++);
        shotsByIndex.set(index, shot);
        const card = document.createElement("article");
        card.className = "glass screenshot-card";
        card.innerHTML = `<img alt="${esc(shot.file)}" loading="lazy" data-shot="${index}"><div class="shot-meta"><b title="${esc(shot.file)}">${esc(shot.file)}</b><small class="muted">${esc(shot.instanceName)} · ${esc(new Date(shot.mtime * 1000).toLocaleString())}</small><select aria-label="Monde associé"></select><button data-reveal>Ouvrir l'emplacement</button></div>`;
        card.onclick = () => { selShot?.card.classList.remove("sel"); selShot = { shot, card }; card.classList.add("sel"); };
        card.ondblclick = () => { card.onclick(); zoomShot(); };
        const groupSelect = card.querySelector("select");
        groupSelect.add(new Option("Non classées", ""));
        for (const world of worldNames) groupSelect.add(new Option(world, world));
        if (shot.group && !worldNames.includes(shot.group)) groupSelect.add(new Option(shot.group, shot.group));
        groupSelect.value = shot.group || "";
        groupSelect.onchange = async () => {
          await call("shot_set_group", { name: shot.instanceName, file: shot.file, group: groupSelect.value });
          await showScreenshots();
        };
        card.querySelector("[data-reveal]").onclick = () => call("shot_reveal", { name: shot.instanceName, file: shot.file });
        grid.append(card);
      }
      root.append(section);
    }
    shotObserver = new IntersectionObserver((entries) => {
      entries.forEach(async ({ isIntersecting, target }) => {
        if (!isIntersecting || target.dataset.loading || target.src) return;
        target.dataset.loading = "1";
        try {
          const shot = shotsByIndex.get(target.dataset.shot);
          const bytes = await call("shot_read", { name: shot.instanceName, file: shot.file });
          const blob = new Blob([bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes)]);
          const url = URL.createObjectURL(blob);
          shotUrls.push(url);
          target.src = url;
        } catch { target.alt += " (illisible)"; }
        shotObserver?.unobserve(target);
      });
    }, { root: screenshots, rootMargin: "250px" });
    screenshots.querySelectorAll("img[data-shot]").forEach((img) => shotObserver.observe(img));
  }
  screenshots.querySelector("#shotRefresh").onclick = showScreenshots;
  const shotBlob = async (s) => { const b = await call("shot_read", { name: s.shot.instanceName, file: s.shot.file }); return new Blob([b instanceof Uint8Array ? b : new Uint8Array(b)], { type: "image/png" }); };
  const needShot = () => { if (!selShot) toast("Sélectionne une capture d'abord.", "info"); return selShot; };
  async function zoomShot() {
    const s = needShot(); if (!s) return;
    const url = URL.createObjectURL(await shotBlob(s));
    document.querySelector(".pmov")?.remove();
    const ov = document.createElement("div"); ov.className = "pmov"; ov.innerHTML = `<img src="${url}" alt="" style="max-width:94vw;max-height:92vh;object-fit:contain">`;
    ov.onclick = () => { ov.remove(); URL.revokeObjectURL(url); }; document.body.append(ov);
  }
  screenshots.querySelector("#shotZoom").onclick = zoomShot;
  screenshots.querySelector("#shotCopy").onclick = async () => {
    const s = needShot(); if (!s) return;
    try { await navigator.clipboard.write([new ClipboardItem({ "image/png": await shotBlob(s) })]); toast("Image copiée.", "ok"); } catch (e) { toast("Copie impossible : " + e, "err"); }
  };
  screenshots.querySelector("#shotShow").onclick = () => { const s = needShot(); if (s) call("shot_reveal", { name: s.shot.instanceName, file: s.shot.file }); };
  screenshots.querySelector("#shotDel").onclick = async () => {
    const s = needShot(); if (!s) return;
    if (!confirm(`Supprimer « ${s.shot.file} » ?`)) return;
    await call("shots_delete", { name: s.shot.instanceName, files: [s.shot.file] }); await showScreenshots();
  };
  screenshots.querySelector("#shotDir").onclick = () => { const i = S.cfg.instances.find((x) => x.name === S.cfg.last) || S.cfg.instances[0]; if (i) call("open_folder", { name: i.name, sub: "screenshots" }); };

  const stats = registerPage({
    id: "stats", label: "Statistiques", icon: "▥", group: "tools",
    html: `<header><div><h2>Statistiques</h2></div><button id="statsRefresh">Actualiser</button></header><p class="muted">Ton temps de jeu, instance par instance.</p><div id="statsSummary" class="cards row"></div><div class="statbars" id="statsBars"></div><h3 class="cap">Par instance</h3><div class="glass panel table-wrap"><table><thead><tr><th>Instance</th><th>Version</th><th>Temps de jeu</th><th>Sessions</th><th>Dernière partie</th></tr></thead><tbody id="statsRows"></tbody></table></div><h3 class="cap">Succès</h3><div id="statsBadges" class="cards row"></div>`,
    onShow: showStats,
  });
  async function showStats() {
    const data = await call("stats_info");
    const rank = data.rank;
    stats.querySelector("#statsSummary").innerHTML = [
      ["Temps de jeu total", `${Math.floor(rank.sec / 3600)} h ${Math.floor(rank.sec % 3600 / 60)} min`],
      ["Sessions", rank.sessions], ["Instance la plus jouée", data.rows.filter((r) => r.sec > 0).sort((a, b) => b.sec - a.sec)[0]?.name || "—"], ["Niveau", `${rank.level} · ${rank.title}`], ["Série actuelle", `${rank.streak} jour(s)`],
    ].map(([label, value]) => `<article class="glass panel stat-card"><small class="muted">${esc(label)}</small><b>${esc(value)}</b></article>`).join("");
    const bars = stats.querySelector("#statsBars"), played = data.rows.filter((r) => r.sec > 0).sort((a, b) => b.sec - a.sec), maxSec = played[0]?.sec || 1;
    bars.innerHTML = played.length ? played.map((r) => `<div class="statbar"><span title="${esc(r.name)}">${esc(r.name)}</span><div class="bar"><i data-w="${Math.max(2, Math.round(r.sec / maxSec * 100))}"></i></div><b>${Math.floor(r.sec / 3600)} h ${Math.floor(r.sec % 3600 / 60)} min</b></div>`).join("") : `<p class="muted">Aucune partie enregistrée pour l'instant. Lance Minecraft : tes statistiques apparaîtront ici.</p>`;
    requestAnimationFrame(() => requestAnimationFrame(() => bars.querySelectorAll("i[data-w]").forEach((i) => { i.style.width = i.dataset.w + "%"; })));
    const rows = stats.querySelector("#statsRows");
    rows.innerHTML = data.rows.length ? "" : `<tr><td colspan="5">${empty("Aucune instance.")}</td></tr>`;
    for (const row of data.rows) {
      const tr = document.createElement("tr");
      tr.innerHTML = `<td>${esc(row.name)}</td><td>${esc(row.mc_version)} · ${esc(row.loader)}</td><td>${Math.floor(row.sec / 3600)} h ${Math.floor(row.sec % 3600 / 60)} min</td><td>${row.sessions}</td><td>${row.last ? esc(new Date(row.last * 1000).toLocaleDateString()) : "—"}</td>`;
      rows.append(tr);
    }
    stats.querySelector("#statsBadges").innerHTML = rank.badges.map((badge) => `<article class="glass panel badge-card ${badge.have ? "earned" : ""}"><b>${badge.have ? "✦" : "◇"} ${esc(badge.name)}</b><small class="muted">${esc(badge.desc)}</small></article>`).join("");
  }
  stats.querySelector("#statsRefresh").onclick = showStats;

  const recommendations = registerPage({
    id: "recommendations", label: "Pour toi", icon: "✧",
    html: `<header><div><h2>Pour toi</h2><p class="muted">Recommandations selon ton style et ton PC.</p></div></header><div class="glass panel"><h3>Ton style de jeu</h3><div class="check-grid"><label class="check"><input type="checkbox" value="pvp"> PvP</label><label class="check"><input type="checkbox" value="creative"> Créatif / construction</label><label class="check"><input type="checkbox" value="tech"> Technique / automatisation</label><label class="check"><input type="checkbox" value="explore"> Exploration / aventure</label></div><div class="profile-fields"><label>Style visuel<select id="recoLook"><option value="any">Peu importe</option><option value="real">Réaliste</option><option value="vanilla">Fidèle à Minecraft</option><option value="cartoon">Cartoon</option></select></label><label>Priorité<select id="recoPrio"><option value="">Équilibrée</option><option value="fps">Performances / FPS</option><option value="beauty">Qualité visuelle</option></select></label></div><button class="primary" id="recoSave">Enregistrer mes préférences</button></div><div class="tools reco-run"><select id="recoInst"></select><button class="primary" id="recoRun">Trouver des mods, shaders et packs</button></div><div id="recoResults"></div>`,
    onShow: async () => {
      const select = recommendations.querySelector("#recoInst");
      select.innerHTML = "";
      for (const i of S.cfg.instances) select.add(new Option(`${i.name} — ${i.mc_version}`, i.name));
      select.value = S.cfg.last || S.cfg.instances[0]?.name || "";
      const profile = await call("reco_profile_get");
      const styles = new Set(profile.styles || []);
      recommendations.querySelectorAll(".check-grid input").forEach((input) => { input.checked = styles.has(input.value); });
      recommendations.querySelector("#recoLook").value = profile.look || "any";
      recommendations.querySelector("#recoPrio").value = profile.prio || "";
    },
  });
  recommendations.querySelector("#recoSave").onclick = async () => {
    const styles = [...recommendations.querySelectorAll(".check-grid input:checked")].map((input) => input.value);
    await call("reco_profile_set", { styles, look: recommendations.querySelector("#recoLook").value, prio: recommendations.querySelector("#recoPrio").value });
    toast("Préférences enregistrées.", "ok");
  };
  recommendations.querySelector("#recoRun").onclick = async () => {
    const name = recommendations.querySelector("#recoInst").value;
    if (!name) return toast("Crée d'abord une instance.", "err");
    const root = recommendations.querySelector("#recoResults");
    root.innerHTML = empty("Recherche de recommandations…");
    const result = await call("reco_build", { name });
    root.innerHTML = "";
    for (const [key, title] of [["mods", "Mods"], ["shaders", "Shaders"], ["packs", "Packs de ressources"]]) {
      const section = document.createElement("section");
      section.className = "recommendation-group";
      section.innerHTML = `<h3 class="cap">${title}</h3><div class="cards row"></div>`;
      const list = section.querySelector(".cards");
      if (!result[key].length) list.innerHTML = empty("Aucune suggestion pour le moment.");
      for (const item of result[key]) {
        const card = document.createElement("article");
        card.className = "glass panel recommendation-card";
        card.innerHTML = `${item.icon_url ? `<img src="${esc(item.icon_url)}" alt="">` : ""}<div><h3>${esc(item.title || item.slug)}</h3><p class="muted">${esc(item.description || "")}</p><a href="https://modrinth.com/${key === "mods" ? "mod" : key === "shaders" ? "shader" : "resourcepack"}/${encodeURIComponent(item.slug)}" target="_blank" rel="noopener">Voir sur Modrinth</a></div>`;
        list.append(card);
      }
      root.append(section);
    }
  };

  const boost = registerPage({
    id: "boost", label: "Boost FPS", icon: "⚡", group: "tools",
    html: `<header><div><h2>Boost FPS</h2></div></header><p class="muted">Réduis le lag en un clic : réglages vidéo, mods de performance, RAM et Windows.</p><p class="ok small" id="boostInstLab"></p><div class="glass panel boostbox"><select id="boostLevel"></select><label class="check"><input type="checkbox" id="boostVideo" checked> Appliquer les réglages vidéo (une sauvegarde de options.txt est faite avant)</label><label class="check"><input type="checkbox" id="boostMods" checked> Installer les mods de performance : Sodium, Lithium, FerriteCore…</label><label class="check"><input type="checkbox" id="boostRam" checked> Optimiser la RAM et les arguments Java (G1GC)</label><div class="tools"><button class="primary" id="boostApply">Booster maintenant</button><button id="boostRestore">Restaurer mes options</button><button id="powerHigh">Mode Windows haute performance</button><select id="boostInst" hidden></select></div><p class="muted" id="boostResult"></p></div><p class="muted small">Astuces : ferme Chrome et les applications lourdes, branche ton PC portable sur secteur, mets à jour ton pilote graphique, et évite les shaders sur un petit PC (ou prends une version « lite »).</p>`,
    onShow: async () => {
      const select = boost.querySelector("#boostInst");
      select.innerHTML = "";
      for (const i of S.cfg.instances) select.add(new Option(`${i.name} — ${i.mc_version}`, i.name));
      select.value = S.cfg.last || S.cfg.instances[0]?.name || "";
      const cur = S.cfg.instances.find((i) => i.name === select.value);
      boost.querySelector("#boostInstLab").textContent = cur ? `Instance : ${cur.name} · ${cur.mc_version} ${cur.loader || ""}` : "";
      const info = await call("boost_levels");
      const levels = boost.querySelector("#boostLevel");
      levels.innerHTML = info.levels.map((level, index) => `<option value="${index}">${esc(level.name)} — ${esc(level.desc)}</option>`).join(""); levels.value = "1";
    },
  });
  boost.querySelector("#boostApply").onclick = async () => {
    const name = boost.querySelector("#boostInst").value;
    if (!name) return toast("Crée d'abord une instance.", "err");
    const inst = S.cfg.instances.find((i) => i.name === name), out = boost.querySelector("#boostResult");
    out.textContent = "Optimisation en cours...";
    const actions = await call("boost_apply", {
      name, level: Number(boost.querySelector("#boostLevel").value),
      video: boost.querySelector("#boostVideo").checked,
      mods: boost.querySelector("#boostMods").checked,
      ram: boost.querySelector("#boostRam").checked,
    });
    const notFabric = boost.querySelector("#boostMods").checked && inst && inst.loader !== "fabric";
    out.textContent = (actions.length ? "Boost appliqué ! " + actions.join(" · ") : "Aucune optimisation sélectionnée.") + (notFabric ? " — Les mods de performance nécessitent une instance Fabric." : "");
  };
  boost.querySelector("#boostRestore").onclick = async () => {
    const name = boost.querySelector("#boostInst").value;
    if (!name) return toast("Crée d'abord une instance.", "err");
    const restored = await call("boost_restore", { name });
    boost.querySelector("#boostResult").textContent = restored ? "Options d'origine restaurées." : "Aucune sauvegarde trouvée.";
  };
  boost.querySelector("#powerHigh").onclick = async () => {
    const changed = await call("power_high");
    toast(changed ? "Mode haute performance activé." : "Ton PC ne permet pas ce mode.", changed ? "ok" : "info");
  };

  const share = registerPage({
    id: "share", label: "Partage", icon: "⇧", group: "tools",
    html: `<header><div><h2>Partage</h2><p class="muted">Exporte ou importe les contenus sélectionnés d'une instance.</p></div></header><div class="cols"><div class="glass panel"><h3>Exporter une instance</h3><label>Instance<select id="shareExportInst"></select></label><div class="check-grid">${[["mods","Mods"],["config","Configurations"],["resourcepacks","Packs de ressources"],["shaderpacks","Shaders"],["saves","Mondes"]].map(([value,label]) => `<label class="check"><input type="checkbox" value="${value}" checked> ${label}</label>`).join("")}</div><div class="btns sm"><button class="primary" id="shareExport">Créer une archive ZIP</button><button id="shareDescribe">Générer une description à partager</button></div><textarea id="shareDesc" class="hidden" readonly rows="4" style="width:100%;margin-top:10px"></textarea></div><div class="glass panel"><h3>Importer une archive</h3><p class="muted">Les fichiers sont ajoutés à une nouvelle instance, sans écraser celles déjà présentes.</p><button class="primary" id="shareImport">Choisir une archive ZIP</button></div></div><p id="shareResult" class="muted"></p>`,
    onShow: () => {
      const select = share.querySelector("#shareExportInst");
      select.innerHTML = "";
      for (const i of S.cfg.instances) select.add(new Option(`${i.name} — ${i.mc_version}`, i.name));
      select.value = S.cfg.last || S.cfg.instances[0]?.name || "";
    },
  });
  share.querySelector("#shareExport").onclick = async () => {
    const name = share.querySelector("#shareExportInst").value;
    if (!name) return toast("Crée d'abord une instance.", "err");
    const folders = [...share.querySelectorAll(".check-grid input:checked")].map((input) => input.value);
    if (!folders.length) return toast("Sélectionne au moins un type de contenu.", "err");
    const path = await call("inst_export", { name, folders });
    if (path) share.querySelector("#shareResult").textContent = `Archive créée : ${path}`;
  };
  share.querySelector("#shareDescribe").onclick = async () => {
    const name = share.querySelector("#shareExportInst").value;
    if (!name) return toast("Crée d'abord une instance.", "err");
    const i = S.cfg.instances.find((x) => x.name === name);
    const [mods, packs, shaders] = await Promise.all([
      call("local_files", { name, kind: "mod" }, true).catch(() => []),
      call("local_files", { name, kind: "resourcepack" }, true).catch(() => []),
      call("local_files", { name, kind: "shader" }, true).catch(() => []),
    ]);
    const parts = [`${name} — ${LOADER_NAMES[i.loader] || i.loader} ${i.mc_version}`, `${mods.length} mod(s)`];
    if (packs.length) parts.push(`${packs.length} pack(s) de ressources`);
    if (shaders.length) parts.push(`${shaders.length} shader(s)`);
    const box = share.querySelector("#shareDesc");
    box.value = parts.join(" · ");
    box.classList.remove("hidden");
    box.select();
  };
  share.querySelector("#shareImport").onclick = async () => {
    const name = await call("inst_import");
    if (name) {
      await loadState();
      share.querySelector("#shareResult").textContent = `Instance importée : ${name}`;
    }
  };

  const doctor = registerPage({
    id: "doctor", label: "Docteur", icon: "✚", group: "tools",
    html: `<header><div><h2>Docteur Solvarix</h2><p class="muted">Analyse la dernière partie (logs, crash-report) et explique les problèmes en clair.</p></div></header><div class="tools"><select id="doctorInst"></select><button class="primary" id="doctorRun">Analyser la dernière partie</button><button id="doctorExport" disabled>Exporter le rapport</button></div><div id="doctorResult"></div>`,
    onShow: () => {
      const select = doctor.querySelector("#doctorInst");
      select.innerHTML = "";
      for (const i of S.cfg.instances) select.add(new Option(`${i.name} — ${i.mc_version}`, i.name));
      select.value = S.cfg.last || S.cfg.instances[0]?.name || "";
    },
  });
  let doctorReport = "";
  doctor.querySelector("#doctorRun").onclick = async () => {
    const name = doctor.querySelector("#doctorInst").value;
    if (!name) return toast("Crée d'abord une instance.", "err");
    const result = doctor.querySelector("#doctorResult");
    result.innerHTML = empty("Analyse en cours…");
    doctor.querySelector("#doctorExport").disabled = true;
    const data = await call("doctor_run", { name, console: "" });
    doctorReport = data.report;
    doctor.querySelector("#doctorExport").disabled = false;
    if (data.empty) { result.innerHTML = empty("Aucun log trouvé : lance Minecraft au moins une fois pour cette instance."); return; }
    if (!data.findings.length) { result.innerHTML = `<div class="glass panel">Aucun problème détecté dans la dernière partie.</div>`; return; }
    result.innerHTML = "";
    for (const finding of data.findings) {
      const card = document.createElement("article");
      card.className = "glass panel";
      card.innerHTML = `<h3>${esc(finding.title)}</h3><p>${esc(finding.detail.join(""))}</p><div class="tools"></div>`;
      const box = card.querySelector(".tools");
      for (const action of finding.actions) {
        const button = document.createElement("button");
        button.className = "primary";
        button.textContent = action.label.join("");
        button.onclick = async () => {
          if (action.kind === "ram") { await call("update_instance", { name, patch: { ram: Number(action.arg) } }); toast("RAM mise à jour.", "ok"); }
          else if (action.kind === "folder") { await call("open_folder", { name, sub: action.arg }); }
          else if (action.kind === "goto") { goto(action.arg.split(":")[0]); }
          else if (action.kind === "login") { goto("settings"); }
          else if (action.kind === "disable") { toast(`Désactive « ${action.arg} » depuis la page Mods.`, "info"); goto("content"); }
        };
        box.append(button);
      }
      result.append(card);
    }
  };
  doctor.querySelector("#doctorExport").onclick = async () => {
    const name = doctor.querySelector("#doctorInst").value;
    const saved = await call("doctor_export", { name, report: doctorReport });
    if (saved) toast(`Rapport exporté : ${saved}`, "ok");
  };

  function fmtSize(bytes) {
    return bytes >= 1048576 ? `${(bytes / 1048576).toFixed(1)} Mo` : `${Math.max(1, Math.round(bytes / 1024))} Ko`;
  }
})();
