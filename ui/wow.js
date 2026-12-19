/* Solvarix · couche « WOW » (comportement).
   - lumière douce qui suit la souris sur les cartes (variables --mx / --my) ;
   - entrée en cascade des éléments quand on ouvre un onglet (classe .sxenter, retirée après ~1 s).
   Ne touche à aucune donnée ni action du launcher. */
(() => {
  "use strict";
  const fine = matchMedia("(hover: hover) and (pointer: fine)").matches;
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;

  if (fine) {
    const SEL = ".sx-inst, .card, .pmrow, .sh-q, .sh-ctl, .oprow, .sh-card";
    let raf = 0, tgt = null, px = 0, py = 0;
    const paint = () => {
      raf = 0; if (!tgt) return;
      const r = tgt.getBoundingClientRect();
      tgt.style.setProperty("--mx", (px - r.left).toFixed(0) + "px");
      tgt.style.setProperty("--my", (py - r.top).toFixed(0) + "px");
    };
    document.addEventListener("pointermove", (e) => {
      const t = e.target.closest?.(SEL); if (!t) return;
      tgt = t; px = e.clientX; py = e.clientY;
      if (!raf) raf = requestAnimationFrame(paint);
    }, { passive: true });
  }

  if (!calm) {
    const enter = (page) => {
      page.classList.add("sxenter");
      clearTimeout(page._sxT);
      page._sxT = setTimeout(() => page.classList.remove("sxenter"), 1100);
    };
    const seen = new WeakSet();
    const watch = (page) => {
      if (seen.has(page)) return; seen.add(page);
      let was = page.classList.contains("on");
      new MutationObserver(() => {
        const now = page.classList.contains("on");
        if (now && !was) enter(page);          // seulement au passage « pas actif -> actif » (pas à nos propres changements de classe)
        was = now;
      }).observe(page, { attributes: true, attributeFilter: ["class"] });
      if (was) enter(page);
    };
    const scan = () => document.querySelectorAll("main .page").forEach(watch);
    scan();
    // les pages créées plus tard par les modules (Boutique, Skins…) sont suivies aussi
    new MutationObserver(scan).observe(document.querySelector("main") || document.body, { childList: true });
  }
})();

/* ═════ wow2 : menu en accordéon + blocs repliables + aide « ? » (comportement uniquement) ═════ */
(() => {
  "use strict";
  /* menu : un seul groupe ouvert à la fois (celui de la page active) */
  const nav = document.getElementById("nav");
  if (nav) {
    const groups = () => [...nav.querySelectorAll(".nav-group")].filter((g) => g.querySelector(":scope > label"));
    const isHome = (g) => g.dataset.navGroup === "home"; /* « Accueil » reste toujours ouvert */
    const openOnly = (g) => groups().forEach((x) => x.classList.toggle("sxfold", x !== g && !isHome(x)));
    const sync = () => { const on = nav.querySelector("button.on"); const g = on && on.closest(".nav-group"); if (g && g.querySelector(":scope > label")) openOnly(g); };
    let init = false;
    const setup = () => {
      groups().forEach((g) => {
        if (isHome(g)) { if (g.classList.contains("sxfold")) g.classList.remove("sxfold"); return; } /* le test évite une boucle avec l'observateur */
        const l = g.querySelector(":scope > label"); if (l._sx) return; l._sx = 1;
        l.setAttribute("role", "button"); l.tabIndex = 0;
        const tog = () => { if (g.classList.contains("sxfold")) openOnly(g); else g.classList.add("sxfold"); };
        l.addEventListener("click", tog);
        l.addEventListener("keydown", (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); tog(); } });
      });
      if (!init && groups().length) { init = true; sync(); }
    };
    setup();
    new MutationObserver((ms) => { setup(); if (ms.some((m) => m.type === "attributes" && m.target.matches && m.target.matches("button.on"))) sync(); })
      .observe(nav, { subtree: true, childList: true, attributes: true, attributeFilter: ["class"] });
  }

  /* accueil : « Mes instances » et « Dernières actualités » repliés par défaut (état mémorisé) */
  const defs = [["sxShelf", "instances"], ["homeNews", "news"]];
  const bindFolds = () => defs.forEach(([id, key]) => {
    const box = document.getElementById(id); if (!box || box._sxf) return;
    const head = box.previousElementSibling; if (!head) return;
    box._sxf = 1; head.classList.add("sxfoldhead"); head.tabIndex = 0; head.setAttribute("role", "button");
    const set = (o) => { box.classList.toggle("sxopen", o); head.classList.toggle("sxopen", o); head.setAttribute("aria-expanded", String(o)); try { localStorage.setItem("sx.fold." + key, o ? "1" : "0"); } catch (e) {} };
    let saved = null; try { saved = localStorage.getItem("sx.fold." + key); } catch (e) {}
    set(saved === "1");
    const toggle = () => set(!box.classList.contains("sxopen"));
    head.addEventListener("click", (e) => { if (e.target.closest("button")) return; toggle(); });
    head.addEventListener("keydown", (e) => { if (e.target === head && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); toggle(); } });
    const count = () => { const n = box.querySelectorAll(":scope > .card, :scope > .sx-inst").length; head.dataset.count = n ? String(n) : ""; };
    count(); new MutationObserver(count).observe(box, { childList: true });
  });
  /* pages Mods & packs : le texte d'aide est derrière un bouton « ? » */
  const bindHelp = () => {
    const pg = document.getElementById("page-content"); const tools = pg && pg.querySelector("header .tools");
    if (!tools || tools.querySelector("#sxHelp")) return;
    const b = document.createElement("button"); b.id = "sxHelp"; b.type = "button"; b.textContent = "?"; b.title = "Afficher / masquer l'aide";
    b.addEventListener("click", () => pg.classList.toggle("sxhelp")); tools.appendChild(b);
  };
  const run = () => { bindFolds(); bindHelp(); };
  run();
  new MutationObserver(run).observe(document.querySelector("main") || document.body, { childList: true, subtree: true });
})();