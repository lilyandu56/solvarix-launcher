/* Capes perso : bibliothèque nommée (import + nom demandé, utilisation, suppression) et cape Solvarix générée avec le logo.
   Rappel : une cape perso est vue par le joueur dans son propre jeu (toutes versions, via un petit relais local).
   Mojang ne distribue que ses propres capes aux autres joueurs : aucun launcher ne peut afficher une cape perso à ceux qui n'ont pas le mod. */
(() => {
  "use strict";
  const $ = (s) => document.querySelector(s);
  const msg = (t) => { const m = $("#skinMsg"); if (m) m.textContent = t; };
  let CAPES = [];

  function ask(title, label, value) {                      // petite boîte de saisie (prompt() n'existe pas dans l'application)
    return new Promise((resolve) => {
      document.querySelector(".pmov")?.remove();
      const ov = document.createElement("div"); ov.className = "pmov";
      ov.innerHTML = `<div class="pmbox glass" style="width:min(460px,100%)"><h3>${title}</h3><p class="muted small">${label}</p>
        <input id="askIn" style="width:100%" maxlength="40"><div class="btns end" style="margin-top:12px"><button data-a="no">Annuler</button><button class="primary" data-a="ok">Enregistrer</button></div></div>`;
      document.body.append(ov);
      const inp = ov.querySelector("#askIn"); inp.value = value || ""; inp.focus(); inp.select();
      const done = (v) => { ov.remove(); resolve(v); };
      ov.querySelector('[data-a="ok"]').onclick = () => done(inp.value.trim());
      ov.querySelector('[data-a="no"]').onclick = () => done(null);
      inp.onkeydown = (e) => { if (e.key === "Enter") done(inp.value.trim()); if (e.key === "Escape") done(null); };
    });
  }

  async function refresh(preview) {
    const r = await call("cape_custom_list", {}, true); CAPES = (r.list || []).filter((c) => c.file !== "solvarix_cape.png");
    const act = r.active || {}; S.cfg.custom_cape = act;
    const sel = $("#ccSel"); sel.innerHTML = '<option value="">Aucune cape perso</option>';
    for (const c of CAPES) { const o = document.createElement("option"); o.value = c.file; o.textContent = c.name + (act.enabled && act.file === c.file ? " (active)" : ""); sel.append(o); }
    sel.value = CAPES.some((c) => c.file === act.file) ? act.file : "";
    label(); if (preview) previewSel();
  }
  function label() {
    const cc = S.cfg?.custom_cape || {}, c = CAPES.find((x) => x.file === cc.file);
    if (cc.enabled && cc.file === "solvarix_cape.png") { $("#ccLab").textContent = "Cape Solvarix active : elle se choisit dans la liste « Capes », et s'affiche dans ton jeu (toutes versions)."; return; }
    $("#ccLab").textContent = cc.enabled && c
      ? `Cape perso active : « ${c.name} » — visible par toi dans le jeu (toutes versions). Les autres joueurs voient ta cape Mojang, car Mojang ne distribue que ses propres capes.`
      : "Aucune cape perso active. Importe un .png (64x32, 46x22 ou 22x17, ou HD) ou crée la cape Solvarix.";
  }
  window.ccRefresh = label;
  async function previewSel() {
    const f = $("#ccSel").value; if (!f || !window.Skin3D) return;
    try { Skin3D.setCape(await call("cape_custom_data", { file: f }, true)); } catch { /* aperçu indisponible */ }
  }

  $("#ccSel").onchange = previewSel;
  $("#ccUse").onclick = async () => {
    const f = $("#ccSel").value; if (!f) return msg("Choisis d'abord une cape perso dans la liste.");
    await call("cape_custom_select", { file: f }); await refresh(true); msg("Cape perso activée (elle s'applique au prochain lancement de Minecraft)");
  };
  $("#ccDel").onclick = async () => {
    const f = $("#ccSel").value, c = CAPES.find((x) => x.file === f); if (!c) return msg("Choisis d'abord une cape perso dans la liste.");
    if (!confirm(`Supprimer la cape perso « ${c.name} » ?`)) return;
    await call("cape_custom_delete", { file: f }); await refresh(false); if (window.Skin3D) Skin3D.setCape(null); msg("Cape perso supprimée");
  };
  $("#capeCustomOff").onclick = async () => { await call("cape_custom_off"); await refresh(false); msg("Cape perso désactivée (ta cape Mojang est utilisée)."); };
  $("#capeImport").onclick = async () => {
    try {
      const file = await call("cape_custom_import"); if (!file) return;
      const base = String(file).replace(/\.png$/i, "");
      const name = await ask("Nom de la cape", "Donne un nom à cette cape pour la retrouver dans ta liste.", base);
      await call("cape_custom_name", { file, name: name || base });
      await refresh(true); msg("Cape perso ajoutée et activée (elle s'applique au prochain lancement de Minecraft)");
    } catch (e) { msg("Erreur : " + e); }
  };

  // Cape Solvarix : fond noir uni et logo centré sur le dos (texture HD 256x128 = 4 x la taille standard).
  async function solvarixCape() {
    const img = await new Promise((res, rej) => { const i = new Image(); i.onload = () => res(i); i.onerror = rej; i.src = "solvarix_cape.png"; });   // cape + elytres (meme texture)
    const c = document.createElement("canvas"); c.width = img.width; c.height = img.height; const g = c.getContext("2d"); g.drawImage(img, 0, 0);
    const art = await new Promise((res) => { const i = new Image(); i.onload = () => res(i); i.onerror = () => res(null); i.src = "capes_gemini/solvarix.png"; });   // illustration Gemini (dos 5:8)
    if (art) {
      const S = img.width / 64, back = document.createElement("canvas"); back.width = 10 * S; back.height = 16 * S;
      const b = back.getContext("2d"); b.imageSmoothingQuality = "high"; b.drawImage(art, 0, 0, back.width, back.height);
      g.drawImage(back, 1 * S, 1 * S);
      for (const wx of [24, 36]) g.drawImage(back, 0, 0, back.width, back.height, wx * S, 2 * S, 10 * S, 20 * S);
    }
    return c.toDataURL("image/png");
  }

  // Cape Solvarix offerte : recréée au lancement si elle manque (supprimée, dossier vidé...) ;
  // si la cape active pointe vers un fichier absent, on la répare avec la Solvarix.
  async function giveSolvarixCape() {
    try {
      const r = await call("cape_custom_list", {}, true);
      const list = r.list || [];
      const present = list.some((c) => c.file === "solvarix_cape.png");
      const act = r.active || {};
      const firstTime = !present && !act.file;   // tout premier lancement : on offre et on active la cape Solvarix
      if (!present || localStorage.getItem("sx.solvarixCapeGiven") !== "13") {
        const data = await solvarixCape();
        await call("cape_custom_save_png", { file: "solvarix_cape.png", name: "Cape Solvarix", data });   // sélectionne la Solvarix...
        localStorage.setItem("sx.solvarixCapeGiven", "13");
        // ...donc on remet le choix précédent de l'utilisateur (autre cape perso, cape Microsoft = désactivée)
        if (!firstTime && act.file && act.file !== "solvarix_cape.png" && list.some((c) => c.file === act.file)) {
          if (act.enabled) await call("cape_custom_select", { file: act.file }); else await call("cape_custom_off");
        } else if (!firstTime && act.file === "solvarix_cape.png" && !act.enabled) await call("cape_custom_off");
      } else if (act.enabled && act.file && !list.some((c) => c.file === act.file)) {
        await call("cape_custom_select", { file: "solvarix_cape.png" });   // cape active supprimée : on répare avec la Solvarix
      }
      await refresh(true);
    } catch { /* réessayé au prochain lancement */ }
  }

  const again = () => refresh(false).catch(() => {});
  setTimeout(() => giveSolvarixCape().then(again), 1500);
  const pg = document.getElementById("page-skins");
  if (pg) new MutationObserver(() => { if (pg.classList.contains("active") || pg.offsetParent) again(); }).observe(pg, { attributes: true, attributeFilter: ["class", "style", "hidden"] });
})();
