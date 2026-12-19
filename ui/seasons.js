// Décorations de saison du launcher : le moteur est celui du site (https://solvarixlauncher.netlify.app).
// On charge seasons.js du site, puis les décors immersifs de fx/ (scène, neige vivante, skieur, thèmes).
// Tous les fichiers de décor de la page du site sont repris, dans le même ordre.
// Si le site est injoignable, on garde la dernière copie reçue, puis la copie embarquée (seasons.engine.js).
(() => {
  "use strict";
  const SITE = "https://solvarixlauncher.netlify.app", URL_ENGINE = `${SITE}/seasons.js`, KEY = "sx_season_engine";
  const FX_FILES = ["fx/core.js", "fx/scene.js", "fx/snow.js", "fx/skier.js",
    "fx/themes/christmas.js", "fx/themes/newyear.js", "fx/themes/solvarix.js", "fx/themes/minecraft.js",
    "fx/themes/thanksgiving.js", "fx/themes/halloween.js", "fx/themes/easter.js", "fx/themes/valentine.js"];
  window.SX_APP = true;
  window.SX_FX_LAUNCHER = true; // lu par fx/core.js : autorise ces décors dans le launcher

  const run = (code) => {
    const s = document.createElement("script");
    s.textContent = code;
    document.head.appendChild(s);
    s.remove();
  };
  // un fichier cassé (déploiement raté) n'est jamais exécuté ni gardé
  const valid = (code) => {
    if (typeof code !== "string" || code.length < 5000 || !code.includes("SXSeasons")) return false;
    try { new Function(code); return true; } catch { return false; }
  };
  // Décors immersifs : fichiers du site chargés l'un après l'autre (l'ordre compte : core.js d'abord)
  const loadFx = () => {
    const link = document.createElement("link");
    link.rel = "stylesheet";
    link.href = `${SITE}/fx/fx.css`;
    document.head.appendChild(link);
    let i = 0;
    const next = () => {
      if (i >= FX_FILES.length) return;
      const s = document.createElement("script");
      s.src = `${SITE}/${FX_FILES[i++]}?t=${Date.now()}`;
      s.onload = next;
      s.onerror = next; // hors ligne : on passe au fichier suivant, la neige de base reste
      document.head.appendChild(s);
    };
    next();
  };
  const embedded = () => {
    const s = document.createElement("script");
    s.src = "seasons.engine.js";
    s.onload = loadFx;
    document.head.appendChild(s);
  };

  (async () => {
    let code = null;
    try {
      const ctl = new AbortController(), t = setTimeout(() => ctl.abort(), 3000);
      const r = await fetch(`${URL_ENGINE}?t=${Date.now()}`, { cache: "no-store", signal: ctl.signal });
      clearTimeout(t);
      if (r.ok) {
        const txt = await r.text();
        if (valid(txt)) { code = txt; try { localStorage.setItem(KEY, txt); } catch { /* stockage plein */ } }
      }
    } catch { /* hors ligne, ou site sans en-tête CORS : on charge alors le fichier par une balise script */ }
    if (code) { run(code); return loadFx(); }
    // Balise script : pas soumise au CORS, donc toujours la version en ligne du site
    const s = document.createElement("script");
    s.src = `${URL_ENGINE}?t=${Date.now()}`;
    s.onload = loadFx;
    s.onerror = () => {
      s.remove();
      try { const c = localStorage.getItem(KEY); if (valid(c)) { run(c); return loadFx(); } } catch { /* illisible */ }
      embedded();
    };
    document.head.appendChild(s);
  })();
})();