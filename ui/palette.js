/* Recherche rapide (Ctrl+K) : pages, instances et actions, comme dans le launcher Python. */
(() => {
  "use strict";
  const $ = (s, r = document) => r.querySelector(s);
  let ov = null, rows = [], cur = 0;

  function entries() {
    const out = [], inst = S.cfg?.instances?.find((i) => i.name === S.cfg.last) || S.cfg?.instances?.[0], acc = S.cfg?.account || {};
    if (inst) out.push(["Lancer Minecraft", inst.name, "▶", () => $("#playBtn")?.click()]);
    out.push(["Mon compte", "Panneau du compte", "•", () => window.AccountPanel?.open()]);
    if (acc.mode !== "microsoft") out.push(["Se connecter avec Microsoft", "", "⇄", () => $("#msLogin")?.click()]);
    out.push(["Ouvrir le dossier de l'instance", inst ? inst.name : "", "•", () => inst && call("open_folder", { name: inst.name, sub: "" })]);
    if (opt("show_dev", false) && inst) out.push(["Aperçu : avertissement mods incompatibles", "Mode développeur · utilise les 2 premiers mods de l'instance", "⚠", async () => { const f = await call("local_files", { name: inst.name, kind: "mod" }, true); window.SolvarixModNotice?.showNotice({ mc: inst.mc_version, inst: inst.name, inactive: f.slice(0, 2).map((x) => x.file.replace(/\.disabled$/, "")), new: ["test"] }); }]);
    out.push(["Actualiser les données", "Actualités et notes de mise à jour", "↻", () => location.reload()]);
    (window.SolvarixPro?.actions?.() || []).forEach((a) => out.push(a));
    document.querySelectorAll("#nav button[data-page]").forEach((b) => {
      if (getComputedStyle(b).display === "none") return; const label = b.querySelector("span")?.textContent.trim(); if (label) out.push([label, "", "→", () => goto(b.dataset.page)]);
    });
    for (const i of S.cfg?.instances || []) {
      out.push([i.name, `Instance · ${i.mc_version || ""} ${i.loader || ""}`, "■", () => {
        const sel = $("#instSel"); if (sel) { sel.value = i.name; sel.dispatchEvent(new Event("change")); }
        toast("Instance sélectionnée : " + i.name, "ok", 2600);
      }]);
    }
    return out;
  }
  function close() { ov?.remove(); ov = null; }
  function refilter() {
    const q = $("#cmdIn", ov).value.trim().toLowerCase().split(/\s+/).filter(Boolean), list = $("#cmdList", ov);
    rows = entries().map((e, n) => ({ e, n, hay: (e[0] + " " + e[1]).toLowerCase() })).filter((r) => q.every((t) => r.hay.includes(t)))
      .map((r) => ({ ...r, s: q.length && r.e[0].toLowerCase().startsWith(q[0]) ? 0 : 1 })).sort((a, b) => a.s - b.s || a.n - b.n).slice(0, 30);
    cur = 0; list.innerHTML = "";
    if (!rows.length) { list.innerHTML = '<li class="muted">Aucun résultat</li>'; return; }
    rows.forEach((r, k) => {
      const li = document.createElement("li"); li.className = k === 0 ? "on" : "";
      li.innerHTML = `<span class="cg">${r.e[2]}</span><span><b>${esc(r.e[0])}</b>${r.e[1] ? `<small class="muted"> ${esc(r.e[1])}</small>` : ""}</span>`;
      li.onclick = () => run(k); list.append(li);
    });
  }
  function run(k) { const r = rows[k]; if (!r) return; close(); setTimeout(r.e[3], 190); }
  function move(d) {
    const items = [...$("#cmdList", ov).children]; if (!rows.length) return;
    items[cur]?.classList.remove("on"); cur = (cur + d + rows.length) % rows.length; items[cur].classList.add("on"); items[cur].scrollIntoView({ block: "nearest" });
  }
  function open() {
    if (ov) return close();
    ov = document.createElement("div"); ov.className = "cmdov";
    ov.innerHTML = `<div class="cmdp glass"><input id="cmdIn" placeholder="Rechercher une page, une instance, une action..." autocomplete="off"><ul id="cmdList"></ul><div class="muted small">Entrée : valider   ·   Échap : fermer   ·   ↑ ↓ : naviguer</div></div>`;
    ov.onclick = (e) => { if (e.target === ov) close(); };
    document.body.append(ov);
    const inp = $("#cmdIn", ov); inp.focus(); inp.oninput = refilter;
    inp.onkeydown = (e) => {
      if (e.key === "Escape") close();
      else if (e.key === "Enter") run(cur);
      else if (e.key === "ArrowDown") { e.preventDefault(); move(1); }
      else if (e.key === "ArrowUp") { e.preventDefault(); move(-1); }
    };
    refilter();
  }
  setTimeout(() => { try { toast("Astuce : Ctrl+K ouvre la recherche rapide.", "info", 6500); } catch { /* toast indisponible */ } }, 4500);
  document.addEventListener("keydown", (e) => { if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); open(); } });
})();
