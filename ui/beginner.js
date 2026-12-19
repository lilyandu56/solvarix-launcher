/* Aide pour débutants : guide d'accueil, page « Aide », info-bulles du menu, explication des loaders. */
(() => {
  "use strict";
  const SX = window.Solvarix; if (!SX) return;
  const { registerPage, goto } = SX;
  const KEY = "sx.guide.hide";
  const store = {
    get: () => { try { return localStorage.getItem(KEY) === "1"; } catch (e) { return false; } },
    set: (v) => { try { localStorage.setItem(KEY, v ? "1" : "0"); } catch (e) { /* stockage indisponible */ } },
  };

  const TIPS = {
    home: "Choisis une instance puis clique sur JOUER pour lancer Minecraft.",
    news: "Les dernières nouvelles de Minecraft et de Solvarix.",
    help: "Explications simples sur le fonctionnement du launcher.",
    instances: "Une instance est une installation de Minecraft à part (sa version, ses mods, ses mondes). Crées-en plusieurs pour ne rien mélanger.",
    content: "Ajoute des mods (modifications du jeu), des packs de textures et des shaders (graphismes) en quelques clics.",
    servers: "Une liste de serveurs pour jouer en ligne avec d'autres joueurs.",
    modpacks: "Un modpack est un ensemble de mods déjà prêt à installer.",
    worlds: "Tes mondes (parties) enregistrés : consulte-les et sauvegarde-les.",
    screenshots: "Toutes tes captures d'écran du jeu.",
    recommendations: "Des idées de mods et de contenus adaptés à ton installation.",
    skins: "Change l'apparence de ton personnage (skin) et ta cape.",
    stats: "Ton temps de jeu et tes statistiques.",
    boost: "Règle le jeu pour qu'il soit plus fluide (plus d'images par seconde).",
    share: "Partage une instance avec un ami.",
    notes: "Ce qui a changé dans chaque version de Solvarix.",
    console: "Affiche les messages techniques du jeu. Utile seulement en cas de problème.",
    doctor: "Cherche et répare automatiquement les problèmes courants.",
    settings: "Compte, langue, apparence et mémoire (RAM).",
  };

  const LOADER_HELP = {
    vanilla: "Minecraft officiel, sans mods. Le plus simple pour débuter.",
    fabric: "Permet d'ajouter des mods. Léger et très répandu.",
    solvarix: "Fabric avec des fonctions Solvarix en plus (par exemple la synchronisation des mods). Version BETA : des bugs sont possibles.",
    quilt: "Proche de Fabric : la plupart des mods Fabric fonctionnent.",
    forge: "Permet d'ajouter des mods. Très répandu, surtout pour les gros mods et les anciennes versions.",
    neoforge: "Le successeur moderne de Forge, pour les versions récentes de Minecraft.",
    legacyfabric: "Fabric pour les très anciennes versions de Minecraft.",
    optifine: "Améliore les performances et ajoute des options graphiques (shaders).",
  };

  const GLOSSARY = [
    ["Instance", "Une installation de Minecraft à part, avec sa propre version, ses mods et ses mondes. Tu peux en avoir plusieurs sans qu'elles se mélangent."],
    ["Version de Minecraft", "Minecraft évolue par versions (1.21, 1.20…). Les mods sont faits pour une version précise : prends la même que celle du mod."],
    ["Loader", "Un outil qui permet à Minecraft de charger des mods (Fabric, Forge, NeoForge, Quilt…). Sans mods, choisis « Vanilla ». Si tu hésites : Vanilla pour jouer normalement, Fabric pour ajouter des mods."],
    ["Solvarix (BETA)", "Le loader de Solvarix, basé sur Fabric, avec des fonctions en plus. Il est en test : des bugs sont possibles."],
    ["Mod", "Une modification qui ajoute ou change des choses dans le jeu (nouveaux objets, créatures, outils…)."],
    ["Modpack", "Un ensemble de mods choisis pour bien fonctionner ensemble, installable en un clic."],
    ["Pack de textures / shader", "Un pack de textures change l'apparence des blocs. Un shader change la lumière, les ombres et l'eau (plus joli, mais plus gourmand)."],
    ["Skin et cape", "Le skin est l'apparence de ton personnage. La cape est un accessoire décoratif."],
    ["RAM (mémoire)", "La mémoire donnée au jeu. Si tu n'es pas sûr, laisse la valeur proposée par le launcher."],
  ];

  const STEPS = [
    ["Connecte ton compte", "Dans « Paramètres », connecte le compte Microsoft qui possède Minecraft Java. Sans compte, tu peux jouer hors-ligne avec un pseudo, mais certains serveurs le refusent."],
    ["Crée une instance", "C'est une installation de Minecraft prête à jouer. Choisis une version et un type (loader). En cas de doute : Vanilla, avec la dernière version."],
    ["Clique sur JOUER", "La première fois, le launcher télécharge tout seul ce qu'il faut (cela peut prendre quelques minutes), puis lance le jeu."],
    ["Ajoute des mods (facultatif)", "Dans « Mods & packs », ajoute des mods pour modifier le jeu. Choisis un loader qui accepte les mods, comme Fabric."],
  ];

  const esc = SX.esc;
  const stepsHtml = `<ol class="sx-steps">${STEPS.map(([t, d]) => `<li><b>${esc(t)}</b><span>${esc(d)}</span></li>`).join("")}</ol>`;
  const gloHtml = `<dl class="sx-glossary">${GLOSSARY.map(([t, d]) => `<dt>${esc(t)}</dt><dd>${esc(d)}</dd>`).join("")}</dl>`;

  const helpPage = registerPage({
    id: "help", label: "Aide", icon: "?", group: "home",
    html: `<header><h2>Aide</h2></header>
      <div class="sx-help">
        <div class="glass panel"><h3>Comment ça marche ?</h3>${stepsHtml}</div>
        <div class="glass panel"><h3>Les mots à connaître</h3>${gloHtml}</div>
        <div class="glass panel"><h3>Un problème ?</h3>
          <p class="muted">Si le jeu ne se lance pas, ouvre « Docteur » : il cherche et répare les problèmes courants. La « Console » affiche les messages du jeu, utile pour comprendre une erreur.</p>
          <div class="sx-actions"><button id="sxGoDoctor">Ouvrir le Docteur</button><button id="sxGuideShow">Réafficher le guide sur l'accueil</button></div>
        </div>
      </div>`,
    init(sec) {
      sec.querySelector("#sxGoDoctor").onclick = () => goto("doctor");
      sec.querySelector("#sxGuideShow").onclick = () => { store.set(false); showGuide(); goto("home"); };
    },
  });

  /* guide visible sur l'accueil */
  let guide = null;
  const showGuide = () => { if (guide) guide.classList.toggle("hidden", store.get()); };
  const buildGuide = () => {
    const stage = document.querySelector("#page-home .stage"); if (!stage || document.getElementById("sxGuide")) return;
    guide = document.createElement("div"); guide.id = "sxGuide"; guide.className = "glass panel sx-guide";
    guide.innerHTML = `<div class="sx-guide-h"><h3>Nouveau ? Voici comment jouer</h3>
        <div><button type="button" id="sxGuideMore">Tout comprendre</button><button type="button" id="sxGuideHide" title="Masquer ce guide" aria-label="Masquer ce guide">✕</button></div></div>
      ${stepsHtml}`;
    stage.after(guide);
    guide.querySelector("#sxGuideMore").onclick = () => goto("help");
    guide.querySelector("#sxGuideHide").onclick = () => { store.set(true); showGuide(); };
    showGuide();
  };

  /* info-bulles du menu */
  const tipNav = () => document.querySelectorAll("#nav button[data-page]").forEach((b) => {
    const t = TIPS[b.dataset.page]; if (t && !b.title) b.title = t;
  });

  /* explication du loader dans « Nouvelle instance » */
  const bindLoader = () => {
    const sel = document.getElementById("niLoader"); if (!sel || sel._sxh) return; sel._sxh = 1;
    const p = document.createElement("p"); p.id = "niLoaderHelp"; p.className = "muted small";
    sel.after(p);
    const upd = () => { p.textContent = (LOADER_HELP[sel.value] || "") + " En cas de doute : Vanilla (sans mods) ou Fabric (avec mods)."; };
    sel.addEventListener("change", upd); upd();
  };

  const init = () => { buildGuide(); tipNav(); bindLoader(); };
  init();
  document.addEventListener("DOMContentLoaded", init);
  new MutationObserver(() => { tipNav(); bindLoader(); }).observe(document.getElementById("nav") || document.body, { childList: true, subtree: true });
  void helpPage;
})();