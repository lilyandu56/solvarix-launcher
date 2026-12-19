/* Solvarix — « Ici, tu es chez toi » : un panneau de confiance, sobre et vérifiable.
   Chaque phrase correspond à ce que fait réellement le launcher (connexion Microsoft par code d'appareil,
   aucun traceur, sources officielles, réparation des fichiers). Rien n'est promis au-delà. */
(() => {
  "use strict";
  const ICON = '<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3l7 3v5c0 4.5-3 8.2-7 10-4-1.8-7-5.5-7-10V6l7-3z"/><path d="M9 12l2.2 2.2L15.5 10"/></svg>';
  const POINTS = [
    ["Connexion officielle", "Ton compte passe par Microsoft (code d’appareil). Ton mot de passe n’est jamais saisi dans le launcher."],
    ["Zéro traceur", "Pas de statistiques d’usage, pas de publicité, pas de pisteur dans le launcher."],
    ["Sources officielles", "Le jeu et les loaders viennent de Mojang, Fabric, Quilt et Paper. Les mods, de Modrinth et CurseForge."],
    ["Fichiers réparables", "Un clic dans une instance vérifie ses fichiers et répare ce qui manque ou est abîmé."],
    ["Chez toi", "Tes instances, tes mondes et tes captures restent sur ton ordinateur."],
    ["Une seule manette", "Pour jouer à la manette, c’est le « Mode manette » de la Boutique. Les autres mods de manette ne sont pas proposés dans la recherche."],
  ];
  let root = null, lastFocus = null;

  function build() {
    root = document.createElement("div");
    root.className = "sxt-wrap";
    root.hidden = true;
    root.innerHTML =
      '<div class="sxt-back" data-close></div>' +
      '<section class="sxt-card" role="dialog" aria-modal="true" aria-labelledby="sxtTitle" tabindex="-1">' +
      '<button class="sxt-x" type="button" data-close aria-label="Fermer">×</button>' +
      '<div class="sxt-head"><span class="sxt-seal">' + ICON + '</span>' +
      '<div><h2 id="sxtTitle">Ici, tu es chez toi</h2>' +
      '<p>Solvarix est fait pour rester propre et sans surprise. Voilà ce qu’il fait vraiment, et tu peux le vérifier.</p></div></div>' +
      '<ul class="sxt-list">' + POINTS.map(([t, p]) => '<li><b>' + t + '</b><span>' + p + '</span></li>').join("") + '</ul>' +
      '<button class="sxt-ok" type="button" data-close>Compris</button>' +
      '</section>';
    root.addEventListener("click", (e) => { if (e.target.closest("[data-close]")) close(); });
    document.body.appendChild(root);
  }
  function open() {
    if (!root) build();
    lastFocus = document.activeElement;
    root.hidden = false;
    document.documentElement.classList.add("sxt-lock");
    requestAnimationFrame(() => { root.classList.add("on"); root.querySelector(".sxt-card").focus({ preventScroll: true }); });
  }
  function close() {
    if (!root || root.hidden) return;
    root.classList.remove("on");
    document.documentElement.classList.remove("sxt-lock");
    setTimeout(() => { root.hidden = true; }, 160);
    try { lastFocus?.focus?.({ preventScroll: true }); } catch {}
  }
  document.addEventListener("keydown", (e) => {
    if (!root || root.hidden) return;
    if (e.key === "Escape") { e.preventDefault(); close(); }
    if (e.key === "Tab") {
      const f = [...root.querySelectorAll("button")].filter((b) => b.offsetParent !== null);
      if (!f.length) return;
      const a = document.activeElement, first = f[0], last = f[f.length - 1];
      if (e.shiftKey && (a === first || a === root.querySelector(".sxt-card"))) { e.preventDefault(); last.focus(); }
      else if (!e.shiftKey && a === last) { e.preventDefault(); first.focus(); }
    }
  });

  function mount() {
    if (document.getElementById("sxtChip")) return;
    const chip = document.createElement("button");
    chip.id = "sxtChip"; chip.type = "button"; chip.className = "sxt-chip";
    chip.setAttribute("aria-label", "Pourquoi tu peux avoir confiance dans Solvarix");
    chip.title = "Ici, tu es chez toi";
    chip.innerHTML = ICON + '<span class="sxt-label">Ici, tu es chez toi</span>';
    chip.addEventListener("click", open);
    const side = document.querySelector("aside.side"), ver = document.getElementById("ver");
    if (side) side.insertBefore(chip, ver || document.getElementById("acct") || null);
    // Petits écrans : la barre latérale disparaît, un bouton rond prend le relais.
    const fab = chip.cloneNode(false);
    fab.id = "sxtFab"; fab.className = "sxt-fab"; fab.type = "button";
    fab.setAttribute("aria-label", "Pourquoi tu peux avoir confiance dans Solvarix");
    fab.innerHTML = ICON;
    fab.addEventListener("click", open);
    document.body.appendChild(fab);
  }
  window.SxTrust = { open, close };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", mount); else mount();
})();
