/* Rix : monnaie du launcher (cœur économique, sans interface : la boutique est dans shop.js).
   Gagnée en jouant (1 Rix / 10 min de jeu, plafonnée par jour, doublée par le Boost), via la connexion
   quotidienne (bonus croissant, série jusqu'à 7 jours) et les quêtes ; dépensée dans la Boutique.
   Stockée dans localStorage (sx.rix) avec un historique (ledger) pour pouvoir auditer les gains.
   Les développeurs du launcher (liste DEVS) ont des Rix infinis : achats gratuits, solde affiché ∞.
   Événements : "rix-changed" (solde / possessions) et "sx-metric" {m, n} (temps de jeu, connexion) pour les quêtes. */
(() => {
  "use strict";
  const { toast } = window.Solvarix;
  const KEY = "sx.rix";
  const MIN = 60000;
  const DAY = 24 * 60 * MIN;
  const PLAY_STEP = 10 * MIN;        // 1 Rix toutes les 10 min de jeu
  const DAILY_PLAY_CAP = 60;         // plafond de Rix gagnés en jouant, par jour (×2 avec le Boost)
  const PRICES = { cape_import: 150, music_mod: 400, skin_menu: 500, boost24: 80 };

  // Développeurs du launcher : Rix infinis. Pseudos Minecraft (insensible à la casse) :
  // bartaci = lilyandu56, WiraXx = WiraXx.
  // Seul un compte Microsoft connecté compte : un pseudo hors-ligne se choisit librement.
  const DEVS = ["bartaci", "wiraxx"];
  function realDev() {
    const a = window.Solvarix.S?.cfg?.account;
    if (!a || a.mode !== "microsoft") return false;
    return DEVS.includes(String(a.username || "").trim().toLowerCase());
  }
  // « Mode joueur » : un développeur peut désactiver ses privilèges pour tester la boutique comme un joueur normal (achats payants, fonctions verrouillées).
  const PKEY = "sx.rix.asPlayer";
  const asPlayer = () => { try { return localStorage.getItem(PKEY) === "1"; } catch { return false; } };
  const setAsPlayer = (v) => { try { v ? localStorage.setItem(PKEY, "1") : localStorage.removeItem(PKEY); } catch {} changed(); pushPerms(); };
  // Mode développeur d'une semaine : récompense du calendrier de l'Avent complet. Tout est gratuit, puis les achats faits pendant ce temps disparaissent.
  const trialActive = () => S.trialUntil > Date.now();
  const isDev = () => (realDev() && !asPlayer()) || trialActive();

  const today = (t = Date.now()) => new Date(t).toLocaleDateString("sv-SE"); // AAAA-MM-JJ local
  const fresh = () => ({ balance: 0, owned: [], aiUntil: 0, boostUntil: 0, streak: 0, lastLogin: "", day: "", dayEarned: 0, playMs: 0, ledger: [], trialUntil: 0, trialLog: [] });
  let S = fresh();
  try { S = { ...fresh(), ...(JSON.parse(localStorage.getItem(KEY)) || {}) }; } catch { /* données corrompues : on repart de zéro */ }
  const save = () => { try { localStorage.setItem(KEY, JSON.stringify(S)); } catch {} };
  const balanceTxt = () => (isDev() ? "∞" : String(S.balance));
  const mult = () => (S.boostUntil > Date.now() ? 2 : 1);
  const changed = () => window.dispatchEvent(new CustomEvent("rix-changed"));
  const metric = (m, n = 1) => window.dispatchEvent(new CustomEvent("sx-metric", { detail: { m, n } }));

  function log(amount, reason) {
    S.ledger.push({ t: Date.now(), amount, reason });
    if (S.ledger.length > 200) S.ledger.splice(0, S.ledger.length - 200);
  }

  // capped = true pour le temps de jeu (plafond journalier), false pour la connexion quotidienne
  function earn(n, reason, capped = true) {
    if (S.day !== today()) { S.day = today(); S.dayEarned = 0; }
    const room = capped ? Math.max(0, DAILY_PLAY_CAP * mult() - S.dayEarned) : n;
    const g = Math.min(n, room);
    if (g <= 0) return 0;
    S.balance += g;
    if (capped) S.dayEarned += g;
    log(g, reason);
    save(); changed();
    return g;
  }

  // gain sans plafond (quêtes, succès)
  function grant(n, reason) {
    if (!(n > 0)) return 0;
    S.balance += n; log(n, reason);
    save(); changed();
    return n;
  }

  const canPay = (price) => isDev() || S.balance >= price;
  function pay(price, reason) {
    if (!canPay(price)) return false;
    if (isDev()) log(0, "achat (dev, gratuit) : " + reason);
    else { S.balance -= price; log(-price, "achat : " + reason); }
    save(); changed();
    return true;
  }

  function dailyLogin() {
    const t = today();
    if (S.lastLogin === t) return;
    S.streak = S.lastLogin === today(Date.now() - DAY) ? Math.min(S.streak + 1, 7) : 1;
    S.lastLogin = t;
    const g = earn(5 + (S.streak - 1) * 3, `connexion (jour ${S.streak})`, false); // 5 à 23 Rix
    save();
    setTimeout(() => metric("login", 1), 0); // la boutique (chargée juste après) écoute déjà
    if (g) toast(`+${g} Rix : connexion du jour (série de ${S.streak} j)`, "ok");
  }

  // temps de jeu : on compte chaque minute où une partie est lancée (classe posée par pro.js)
  setInterval(() => {
    if (!document.body.classList.contains("sx-playing")) return;
    S.playMs += MIN;
    if (S.playMs >= PLAY_STEP) { S.playMs -= PLAY_STEP; const k = mult(); earn(k, k > 1 ? "temps de jeu (boost x2)" : "temps de jeu"); }
    save();
  }, MIN);

  // le compte est chargé après ce module (loadState async) : on prévient l'interface si le statut dev change
  let shown = "";
  setInterval(() => { const t = balanceTxt(); if (t !== shown) { shown = t; changed(); } }, 2000);

  // Cape perso : import bloqué tant que la fonction n'est pas achetée (la cape Solvarix reste gratuite)
  document.addEventListener("click", (e) => {
    if (!e.target.closest?.("#capeImport") || S.owned.includes("cape_import") || isDev()) return;
    e.stopImmediatePropagation();
    e.preventDefault();
    toast(`Importer une cape perso coûte ${PRICES.cape_import} Rix (tu as ${S.balance}). Voir l'onglet Boutique.`);
  }, true);

  function trialStart(days = 7) { S.trialUntil = Date.now() + days * DAY; S.trialLog = []; save(); changed(); pushPerms(); }
  function trialAdd(id) { if (trialActive() && !S.trialLog.includes(id)) { S.trialLog.push(id); save(); } }
  // Fin du mode d'une semaine : renvoie (une seule fois) les articles achetés pendant ce temps, que la boutique retire de l'inventaire.
  function trialExpired() {
    if (!S.trialUntil || trialActive()) return null;
    const ids = S.trialLog || [];
    S.trialUntil = 0; S.trialLog = []; save(); changed(); pushPerms();
    return ids;
  }

  // API pour les autres modules (boutique...)
  window.Rix = {
    trial: { active: trialActive, left: () => Math.max(0, S.trialUntil - Date.now()), start: trialStart, add: trialAdd, expired: trialExpired },
    PRICES,
    balance: () => (isDev() ? Infinity : S.balance),
    balanceTxt,
    isDev,
    realDev,
    asPlayer,
    setAsPlayer,
    canPay,
    pay,
    grant,
    earn,
    owns: (id) => S.owned.includes(id),
    own(id) { if (!S.owned.includes(id)) { S.owned.push(id); save(); changed(); } },
    disown(id) { if (S.owned.includes(id)) { S.owned = S.owned.filter((x) => x !== id); save(); changed(); } },
    boostLeft: () => Math.max(0, S.boostUntil - Date.now()),
    extendBoost(ms) { S.boostUntil = Math.max(Date.now(), S.boostUntil) + ms; save(); changed(); },
    info() {
      const dayLeft = Math.max(0, DAILY_PLAY_CAP * mult() - (S.day === today() ? S.dayEarned : 0));
      return { dev: isDev(), streak: S.streak, dayLeft, toNext: Math.ceil((PLAY_STEP - S.playMs) / MIN), ledger: S.ledger.slice(-8).reverse(), boost: mult() > 1 };
    },
  };

  // Saisons des effets de SolvarixSync (jour/mois, bornes incluses). Un effet saisonnier n'est actif en jeu que pendant sa saison ;
  // le compte développeur peut tout tester toute l'année. La boutique ne vend que les effets de la saison en cours.
  const SEASONS = {
    noel: { n: "Noël", from: [12, 1], to: [1, 3] },
    valentine: { n: "Saint-Valentin", from: [2, 1], to: [2, 15] },
    spring: { n: "Printemps", from: [3, 20], to: [6, 20] },
    summer: { n: "Été", from: [6, 21], to: [9, 21] },
    autumn: { n: "Automne", from: [9, 22], to: [11, 30] },
    halloween: { n: "Halloween", from: [10, 15], to: [11, 2] },
    // Semaines d'anniversaire : celui de Minecraft (17 mai) et celui de SolvarixLauncher (dépôt créé le 3 novembre 2026).
    mcbday: { n: "Anniversaire de Minecraft", from: [5, 14], to: [5, 20] },
    sxbday: { n: "Anniversaire de Solvarix", from: [10, 31], to: [11, 6] },
  };
  const FX_SEASON = { fx_snow: "noel", fx_lights: "noel", fx_hearts: "valentine", fx_petals: "spring", fx_fireflies: "summer", fx_leaves: "autumn", fx_bats: "halloween", fx_webs: "halloween", fx_confetti: ["mcbday", "sxbday"] };   // une chaîne, ou la liste des saisons où l'effet est actif
  function seasonActive(id, d = new Date()) {
    const s = SEASONS[id]; if (!s) return true;
    const k = (d.getMonth() + 1) * 100 + d.getDate(), a = s.from[0] * 100 + s.from[1], b = s.to[0] * 100 + s.to[1];
    return a <= b ? k >= a && k <= b : k >= a || k <= b;
  }
  const fmtDay = (md) => `${md[1]} ${["", "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."][md[0]]}`;
  const seasonRange = (id) => { const s = SEASONS[id]; return s ? `${fmtDay(s.from)} au ${fmtDay(s.to)}` : ""; };
  const seasonsOf = (id) => [].concat(FX_SEASON[id] || []);
  const fxActive = (id) => { const l = seasonsOf(id); return !l.length || l.some((s) => seasonActive(s)); };
  const fxRange = (id) => seasonsOf(id).map(seasonRange).join(" ou ");
  Object.assign(window.Rix, { seasons: SEASONS, fxSeason: FX_SEASON, seasonActive, seasonRange, seasonsOf, fxActive, fxRange });

  // Fonctions payantes du mod SolvarixSync (lecteur de musique, vestiaire de skins) : le launcher dit au jeu ce qui est débloqué
  let lastPerm = "";
  function pushPerms() {
    const has = (id) => isDev() || S.owned.includes(id);
    const fx = (id) => has(id) && (fxActive(id) || (realDev() && !asPlayer()));   // effet saisonnier : seulement pendant sa saison
    const music = has("music_mod"), skins = has("skin_menu");
    const snow = fx("fx_snow"), lights = fx("fx_lights"), dash = has("fx_dash");
    const more = [fx("fx_leaves"), fx("fx_bats"), fx("fx_webs"), fx("fx_petals"), fx("fx_fireflies"), fx("fx_hearts"), fx("fx_confetti")];
    const key = `${music}|${skins}|${snow}|${lights}|${dash}|${more.join(",")}`;
    if (key === lastPerm) return;
    lastPerm = key;
    Promise.resolve(window.Solvarix.call("sx_perms", { music, skins, snow, lights, dash, more }, true)).catch(() => { lastPerm = ""; });
  }
  window.addEventListener("rix-changed", pushPerms);
  setInterval(pushPerms, 5000);
  pushPerms();

  dailyLogin();
  shown = balanceTxt();
})();