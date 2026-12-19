// Correctifs d'interface (chargé en dernier). Ne touche pas aux autres fichiers : garde-fous et rustines par-dessus.
(() => {
  const $ = (s, r = document) => r.querySelector(s);
  const SX = window.Solvarix || {};

  // 1. Clic droit : app.js ne laissait le menu natif que sur input/.console/.notes, ce qui bloquait
  //    copier/coller dans les <textarea> (champs de saisie). Écouteur en capture => il passe avant celui d'app.js.
  document.addEventListener("contextmenu", (e) => {
    if (e.target.closest?.("textarea, [contenteditable='true'], .toast, .host-log")) e.stopImmediatePropagation();
  }, true);

  // 2. Fenêtre « Nouvelle instance »
  const modal = $("#modal");
  if (modal) {
    // clic sur le fond = fermer
    modal.addEventListener("mousedown", (e) => { if (e.target === modal) modal.classList.add("hidden"); });
    // à l'ouverture : focus + sélection du nom (évite de devoir cliquer avant de taper)
    new MutationObserver(() => {
      if (modal.classList.contains("hidden")) return;
      const n = $("#niName"); if (n) { n.focus(); n.select(); }
    }).observe(modal, { attributes: true, attributeFilter: ["class"] });
  }
  // double-clic sur « Créer » => deux instances créées : on neutralise le bouton pendant la création
  $("#niOk")?.addEventListener("click", (e) => {
    const b = e.currentTarget;
    b.disabled = true;
    setTimeout(() => { if (modal && !modal.classList.contains("hidden")) b.disabled = false; }, 2500);
  });

  // 3. Skins : après suppression du dernier skin, le nom et l'aperçu de l'ancien restaient affichés
  const grid = $("#skinGrid");
  if (grid) {
    new MutationObserver(() => {
      if (grid.querySelector(".skin")) return;
      const n = $("#skinName"); if (n) n.textContent = "";
      $("#skinCanvas")?.getContext("2d")?.clearRect(0, 0, 16, 32);
    }).observe(grid, { childList: true });
  }

  // 4. Ctrl+chiffre vers une entrée de menu inexistante : TypeError dans app.js
  document.addEventListener("keydown", (e) => {
    if (e.ctrlKey && e.key >= "1" && e.key <= "8" && !document.querySelectorAll("#nav button")[+e.key - 1]) e.stopImmediatePropagation();
  }, true);

  // 5. Courses entre requêtes : si on change vite de loader / d'onglet / de recherche, une réponse lente pouvait écraser la plus récente.
  //    On exécute les appels l'un après l'autre (chaque appel relit l'état actuel de l'interface quand il démarre).
  const serial = (name) => {
    const orig = window[name];
    if (typeof orig !== "function") return;
    let chain = Promise.resolve();
    window[name] = (...a) => (chain = chain.then(() => orig(...a)).catch(() => {}));
  };
  serial("fillVersions");
  serial("mrSearch");
  // ces deux écouteurs avaient capturé l'ancienne fonction
  if ($("#niLoader")) $("#niLoader").onchange = () => window.fillVersions();
  if ($("#niSnap")) $("#niSnap").onchange = () => window.fillVersions();

  // 6. Filtre des actualités : « 1 an » affichait tout (365 était converti en « tout ») et la liste annonçait « 1 an » par défaut.
  window.filteredNews = function () {
    const r = String(SX.opt ? SX.opt("news_range", "all") : "all");
    const min = r === "all" || r === "custom" ? 0 : Date.now() - Number(r) * 864e5;
    return (SX.S?.news?.news || []).filter((e) => { const t = Date.parse(e.date); return !isNaN(t) && t >= min; });
  };

  // 7. « Mode développeur » : le réglage disait afficher la Console, mais le menu de gauche les montrait toujours.
  const DEV = ["console"];
  const applyDev = () => {
    const on = !!(SX.opt && SX.opt("show_dev", false));
    for (const p of DEV) document.querySelectorAll(`#nav button[data-page="${p}"]`).forEach((b) => b.classList.toggle("hidden", !on));
  };
  document.addEventListener("change", (e) => { if (e.target?.id === "setDev") applyDev(); });

  // la configuration est chargée en asynchrone : on attend qu'elle soit là
  let tries = 0;
  const wait = setInterval(() => {
    if (SX.S?.cfg) {
      clearInterval(wait);
      applyDev();
      if (!("news_range" in SX.S.cfg)) {              // le sélecteur affichait « 1 an » alors que tout était listé
        SX.setOpt("news_range", "all").then(() => { const s = $("#newsRange"); if (s) s.value = "all"; }).catch(() => {});
      }
    } else if (++tries > 150) clearInterval(wait);
  }, 100);

  // 8. Docteur : changer d'instance laissait l'ancien rapport affiché et exportable pour la mauvaise instance
  $("#doctorInst")?.addEventListener("change", () => {
    const r = $("#doctorResult"); if (r) r.innerHTML = "";
    const x = $("#doctorExport"); if (x) x.disabled = true;
  });
})();
