/* Mods désactivés faute de version compatible : avertissement, puis recherche de mods similaires (comme dans le launcher Python). */
(() => {
  "use strict";
  const nf = (n) => Number(n || 0).toLocaleString("fr-FR");
  function modal(html) {
    document.querySelector(".pmov")?.remove();
    const ov = document.createElement("div"); ov.className = "pmov";
    ov.innerHTML = `<div class="pmbox glass" style="width:min(540px,100%)">${html}</div>`; document.body.append(ov); return ov;
  }
  function showNotice(info) {
    const names = info.inactive || [];
    if (!names.length || (opt("hide_mod_notice", false) && !(info.new || []).length)) return;
    const ov = modal(`<h3>⚠ Certains mods ne sont pas disponibles sur Minecraft ${esc(info.mc || "")}</h3>
      <p class="muted small">Aucune version compatible n'existe pour cette version de Minecraft : ils ne seront pas chargés dans cette instance. Ils sont désactivés automatiquement pour que le jeu démarre normalement, et se réactiveront tout seuls si une version compatible apparaît.</p>
      <ul class="files pmlist">${names.map((n) => `<li>⏸ ${esc(n)}</li>`).join("")}</ul>
      <label class="check"><input type="checkbox" id="mnHide"${opt("hide_mod_notice", false) ? " checked" : ""}> Ne plus afficher ce message (sauf nouveaux mods désactivés)</label>
      <p><b>Voulez-vous chercher un mod similaire qui fonctionne sur cette version ?</b></p>
      <div class="btns end"><button data-a="no">Non merci</button><button class="primary" data-a="yes">Oui, chercher</button></div>`);
    ov.querySelector("#mnHide").onchange = (e) => setOpt("hide_mod_notice", e.target.checked);
    ov.querySelector('[data-a="no"]').onclick = () => ov.remove();
    ov.querySelector('[data-a="yes"]').onclick = async () => { ov.remove(); await offer(info); };
  }
  async function offer(info) {
    const inst = S.cfg.instances.find((i) => i.name === info.inst) || S.cfg.instances.find((i) => i.name === S.cfg.last);
    if (!inst || !(info.inactive || []).length) return;
    toast("Recherche de mods similaires...", "info", 4000);
    let res; try { res = await call("mods_alternatives", { name: inst.name, names: info.inactive }); } catch { return; }
    const ov = modal(`<h3>Mods similaires disponibles sur Minecraft ${esc(inst.mc_version)} — coche ceux à installer</h3><div class="pmlist" id="altList"></div>
      <div class="btns end" style="margin-top:12px"><button data-a="no">Fermer</button><button class="primary" data-a="ok">Installer la sélection</button></div>`);
    const box = ov.querySelector("#altList");
    for (const [name, r] of Object.entries(res)) {
      box.insertAdjacentHTML("beforeend", `<p><b>⏸ ${esc(r.title || name)}</b></p>`);
      if (!r.alts.length) box.insertAdjacentHTML("beforeend", `<p class="muted small" style="margin-left:18px">Aucun mod similaire trouvé</p>`);
      for (const a of r.alts) box.insertAdjacentHTML("beforeend", `<label class="check" style="margin-left:18px" title="${esc(a.description || "")}"><input type="checkbox" value="${esc(a.project_id)}"> ${esc(a.title)} <span class="muted">(${nf(a.downloads)})</span></label>`);
    }
    ov.querySelector('[data-a="no"]').onclick = () => ov.remove();
    ov.querySelector('[data-a="ok"]').onclick = async () => {
      const ids = [...ov.querySelectorAll("input:checked")].map((c) => c.value); ov.remove();
      if (!ids.length) return;
      toast("Installation...", "info", 3000); const done = [];
      for (const pid of ids) { try { done.push(...(await call("mr_install", { name: inst.name, pid, kind: "mod" }))); } catch { /* erreur déjà affichée */ } }
      if (done.length) toast("Installé :\n" + done.join("\n"), "ok", 8000);
    };
  }
  listen("notice", ({ payload }) => {
    const up = payload.updated || [];
    if (up.length) toast(`${up.length} mod(s) mis à jour avant le lancement :\n` + up.slice(0, 8).join("\n"), "ok", 9000);
    showNotice(payload);
  });
  window.SolvarixModNotice = { showNotice };
})();
