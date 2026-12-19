/* Boutique Solvarix : style « item shop » (Fortnite) dans l'esprit Minecraft.
   - À la une : sélection qui change chaque semaine (lundi 00h00), 1 article vedette + 5 articles tirés d'un lot de cosmétiques ;
   - Toujours disponible : les classiques + les utilitaires (cape perso, lecteur de musique et vestiaire de skins en jeu, boost de Rix) ;
   - Quêtes : du jour, de la semaine et succès ; les quêtes « en jeu » sont validées par le mod SolvarixSync (lignes « q ... ») ;
   - Inventaire : équiper capes et thèmes achetés.
   Tout se paie en Rix (voir rix.js). État de la boutique : localStorage « sx.shop ». */
(() => {
  "use strict";
  const { registerPage, toast, esc, call, listen } = window.Solvarix;
  const KEY = "sx.shop";
  const MIN = 60000, HOUR = 60 * MIN, DAY = 24 * HOUR;

  /* ───────────── Catalogue ───────────── */
  const RAR = {
    common: { n: "Commun", c: "#a7adb4" }, rare: { n: "Rare", c: "#3f8cff" },
    epic: { n: "Épique", c: "#b46cff" }, legendary: { n: "Légendaire", c: "#ffb020" },
  };
  const PAL = { K: "#1f1f1f", Y: "#ffd93b", y: "#e0a81a", O: "#f28c1e", R: "#e5342f", r: "#a81f1f", G: "#4fcb3c", g: "#2b8a22", B: "#3f7fe5", b: "#2450a8", C: "#5eede3", c: "#1fb3ad", W: "#ffffff", L: "#cfcfcf", D: "#8c8c8c", d: "#555555", T: "#f2c48d" };
  const EMB = {
    creeper: ["........", ".KK..KK.", ".KK..KK.", "...KK...", "..KKKK..", "..KKKK..", "..K..K..", "........"],
    diamond: ["..CCCC..", ".CWWCCc.", "CCWCCCcc", ".CCCCCc.", ".CCCCcc.", "..CCcc..", "...Cc...", "....c..."],
    fire: ["....R...", "...RR...", "..RRR.R.", ".RRORRR.", ".RROORR.", "RROOYORR", "RROYYORR", ".RROORR."],
    star: ["...YY...", "...YY...", "YYYYYYYy", ".YYYYYy.", "..YYYy..", "..YYYy..", ".YYy.yy.", ".Yy...y."],
    moon: ["..YYY...", ".YYY....", "YYY.....", "YYY.....", "YYY.....", ".YYYY...", "..yYYYY.", "....yyy."],
    bolt: ["....YYY.", "...YYY..", "..YYY...", ".YYYYYY.", "....YY..", "...YY...", "..YY....", "..Y....."],
    crown: ["........", "........", "Y..YY..Y", "YY.YY.YY", "YYYYYYYY", "YYRYYRYY", "YYYYYYYY", "yyyyyyyy"],
    sun: ["Y..YY..Y", ".Y.YY.Y.", "..OOOO..", "YYOYYOYY", "YYOYYOYY", "..OOOO..", ".Y.YY.Y.", "Y..YY..Y"],
    globe: ["..BBBB..", ".BGGBBb.", "BGGGBBBb", "BGGBBGGb", "BBBBBGGb", "BBGBBGbb", ".BGGBbb.", "..bbbb.."],
  };
  const CAPES = {
    creeper: { n: "Cape Creeper", base: "#3a9a2f", edge: "#1d5a17", emb: "creeper", r: "common", p: 100, d: "Le classique qui fait sss… derrière toi." },
    diamant: { n: "Cape Diamant", base: "#1c7f86", edge: "#0e4a50", emb: "diamond", r: "rare", p: 180, d: "Une cape qui brille comme un filon de diamant." },
    lune: { n: "Cape Clair de Lune", base: "#1b2050", edge: "#0c0f2a", emb: "moon", r: "rare", p: 180, d: "Pour les longues nuits de minage." },
    eclair: { n: "Cape Éclair", base: "#2a2a2a", edge: "#0d0d0d", emb: "bolt", r: "rare", p: 180, d: "Rapide, nerveuse, électrique." },
    terre: { n: "Cape Terre", base: "#1e4a96", edge: "#0f2a5a", emb: "globe", r: "rare", p: 180, d: "Explore tous les mondes." },
    nether: { n: "Cape du Nether", base: "#6a1a14", edge: "#2e0a07", emb: "fire", r: "epic", p: 300, d: "Forgée dans les flammes du Nether." },
    etoile: { n: "Cape Étoile d'Or", base: "#8a6a12", edge: "#4a3a08", emb: "star", r: "epic", p: 300, d: "Une étoile dorée dans le dos." },
    soleil: { n: "Cape Soleil", base: "#c06a10", edge: "#6a3a08", emb: "sun", r: "epic", p: 300, d: "Chaude et lumineuse, même en pleine nuit." },
    royale: { n: "Cape Royale", base: "#4b1d7a", edge: "#d9a520", emb: "crown", r: "legendary", p: 500, d: "Réservée aux rois et reines du serveur." },
  };
  // couleurs : accent, accent2, accent3, accent foncé, texte sur accent
  const THEMES = {
    redstone: { n: "Thème Redstone", c: ["#e5342f", "#ff5a50", "#ff8d85", "#8f1b1b", "#ffffff"], r: "common", p: 100, d: "Le launcher passe à la redstone." },
    lapis: { n: "Thème Lapis", c: ["#3f7fe5", "#6aa0ff", "#9bc0ff", "#2450a8", "#ffffff"], r: "common", p: 100, d: "Un bleu lapis-lazuli profond." },
    amethyste: { n: "Thème Améthyste", c: ["#9b5be0", "#b985f0", "#d4b3fa", "#6a35a8", "#ffffff"], r: "rare", p: 180, d: "Des reflets d'amas d'améthyste." },
    or: { n: "Thème Or", c: ["#f5c542", "#ffd866", "#ffe9a3", "#b8891a", "#2b2000"], r: "rare", p: 180, d: "Tout est doré, comme un trésor." },
    diamant: { n: "Thème Diamant", c: ["#3fe0d8", "#6af0e9", "#a3f7f2", "#1fa8a1", "#002b29"], r: "rare", p: 180, d: "Cyan éclatant façon diamant." },
    cerisier: { n: "Thème Cerisier", c: ["#ff8fb8", "#ffb0cd", "#ffd0e1", "#c4527f", "#3b0016"], r: "epic", p: 300, d: "Des pétales de cerisier rose." },
    nether: { n: "Thème Nether", c: ["#d9462f", "#f06a4e", "#ff9a80", "#7a1f15", "#ffffff"], r: "epic", p: 300, d: "Braises et lave en continu." },
    end: { n: "Thème End", c: ["#c28bff", "#d9b3ff", "#ecd6ff", "#7a4bbd", "#14001f"], r: "legendary", p: 500, d: "Le violet profond de l'End." },
    // Exclusifs du calendrier de l'Avent : jamais en vente.
    givre: { n: "Thème Givre", c: ["#7fd4ff", "#a8e4ff", "#d4f3ff", "#3a8fc4", "#00243a"], r: "rare", p: 0, x: true, ev: "advent", d: "Un bleu glacé et givré. Cadeau du calendrier de l'Avent." },
    noel: { n: "Thème Noël", c: ["#d8302f", "#ff5a4f", "#ff9a8f", "#1f7a3a", "#ffffff"], r: "epic", p: 0, x: true, ev: "advent", d: "Rouge et vert de Noël. Cadeau du calendrier de l'Avent." },
    mcbday: { n: "Thème Anniversaire Minecraft", c: ["#5bb04a", "#8fdc6e", "#d6f5b8", "#8b5a2b", "#1a2a12"], r: "epic", p: 0, x: true, ev: "mcbday", d: "Vert herbe et or pour l'anniversaire de Minecraft. Cadeau de la semaine d'anniversaire." },
    sxbday: { n: "Thème Anniversaire Solvarix", c: ["#10d98a", "#ffd35a", "#e6fff3", "#0a7a52", "#04140e"], r: "legendary", p: 0, x: true, ev: "sxbday", d: "Émeraude et or pour l'anniversaire de SolvarixLauncher. Cadeau de la semaine d'anniversaire." },
  };
  // Palette complète à partir d'une seule couleur (même calcul que le launcher pour ses couleurs de base).
  const mixHex = (c, to, k) => "#" + [1, 3, 5].map((o) => {
    const a = parseInt(c.slice(o, o + 2), 16), b = parseInt(to.slice(o, o + 2), 16);
    return Math.round(a + (b - a) * k).toString(16).padStart(2, "0");
  }).join("");
  const mkPal = (c) => {
    const [R, G, B] = [1, 3, 5].map((o) => parseInt(c.slice(o, o + 2), 16) / 255);
    return [c, mixHex(c, "#ffffff", .22), mixHex(c, "#ffffff", .45), mixHex(c, "#000000", .35), 0.2126 * R + 0.7152 * G + 0.0722 * B > 0.45 ? "#1b2a00" : "#ffffff"];
  };
  // Les anciennes couleurs du réglage « thème » du launcher, maintenant à acheter ici.
  for (const [k, n, c, r, p] of [
    ["creeper", "Creeper", "#45b828", "common", 100], ["ocean", "Océan", "#2f7de1", "common", 100], ["rouge", "Rouge", "#d64545", "common", 100],
    ["cyan", "Cyan", "#12b5c9", "common", 100], ["lime", "Citron vert", "#8bc34a", "common", 100],
    ["solar", "Nova", "#7c5cff", "rare", 180], ["emerald", "Émeraude", "#1f9d55", "rare", 180], ["violet", "Violet", "#8b5cf6", "rare", 180], ["rose", "Rose", "#e0457b", "rare", 180],
  ]) THEMES[k] = { n: "Thème " + n, c: mkPal(c), r, p, d: "La couleur « " + n + " » du launcher." };
  const ITEMS = {};
  for (const [k, v] of Object.entries(CAPES)) ITEMS["cape_" + k] = { id: "cape_" + k, type: "cape", key: k, name: v.n, desc: v.d, rarity: v.r, price: v.p };
  for (const [k, v] of Object.entries(THEMES)) ITEMS["theme_" + k] = { id: "theme_" + k, type: "theme", key: k, name: v.n, desc: v.d, rarity: v.r, price: v.p, x: !!v.x, ev: v.ev };
  const P = window.Rix.PRICES;
  ITEMS.boost24 = { id: "boost24", type: "boost", name: "Boost Rix x2 (24 h)", desc: "Double les Rix gagnés en jouant, et le plafond du jour, pendant 24 h.", rarity: "rare", price: P.boost24 };
  ITEMS.music_mod = { id: "music_mod", type: "tool", name: "Lecteur de musique en jeu", desc: "Affiche dans le menu Échap la musique en cours (pochette, titre, logo du site) avec précédent, pause et suivant. Déblocage définitif.", rarity: "epic", price: P.music_mod };
  ITEMS.skin_menu = { id: "skin_menu", type: "tool", name: "Vestiaire de skins en jeu", desc: "Change de skin depuis le menu de Minecraft, sans quitter le jeu. Déblocage définitif.", rarity: "legendary", price: P.skin_menu };
  // Effets « fun » de SolvarixSync dans les menus de Minecraft. Chacun n'est actif que pendant sa saison (la boutique ne vend que ceux de la saison en cours,
  // ce que tu possèdes revient chaque année), ou cadeau du calendrier de l'Avent. Le tableau de bord, lui, marche toute l'année.
  const seasonTxt = (id) => ` Actif du ${window.Rix.fxRange(id)}, puis en veille jusqu'à l'année suivante.`;
  const fxItem = (id, name, desc, rarity, price) => { ITEMS[id] = { id, type: "tool", name, desc: desc + (window.Rix.seasonsOf(id).length ? seasonTxt(id) : " Actif toute l'année."), rarity, price }; };
  fxItem("fx_snow", "Neige dans les menus", "De la neige tombe sur l'écran titre et le menu Échap de Minecraft.", "rare", 150);
  fxItem("fx_lights", "Guirlande lumineuse", "Une guirlande scintillante court en haut de l'écran titre et du menu Échap.", "rare", 150);
  fxItem("fx_hearts", "Cœurs flottants", "Des cœurs montent doucement dans les menus.", "rare", 150);
  fxItem("fx_petals", "Pétales de cerisier", "Des pétales roses dérivent dans les menus.", "rare", 150);
  fxItem("fx_fireflies", "Lucioles d'été", "Des lucioles dorées errent et pulsent dans les menus.", "rare", 150);
  fxItem("fx_leaves", "Feuilles d'automne", "Des feuilles rousses tournoient dans les menus.", "rare", 150);
  fxItem("fx_bats", "Chauves-souris", "Des chauves-souris traversent les menus en battant des ailes.", "epic", 200);
  fxItem("fx_confetti", "Confettis de fête", "Des confettis multicolores tombent dans les menus : réservé aux semaines d'anniversaire.", "epic", 200);
  fxItem("fx_webs", "Toiles d'araignée", "Des toiles d'araignée dans les coins des menus.", "rare", 150);
  fxItem("fx_dash", "Tableau de bord en jeu", "Dans le menu Échap : durée de session, coordonnées, dimension (et jours avant Noël à l'approche des fêtes).", "epic", 250);
  const FX = ["fx_snow", "fx_lights", "fx_hearts", "fx_petals", "fx_fireflies", "fx_leaves", "fx_bats", "fx_webs", "fx_confetti", "fx_dash"];
  const ICON_IDS = new Set([...FX, "mod_controllable"]);    // icônes pixel art générées (dossier icons/)
  const fxInSeason = (id) => window.Rix.fxActive(id);
  const fxTag = (id) => { const l = window.Rix.seasonsOf(id); return l.length > 1 ? "Anniversaires" : l.length ? window.Rix.seasons[l[0]].n : ""; };
  // Mode manette : le mod Controllable (MrCrayfish) s'installe en un clic dans tes instances Fabric / NeoForge 26.x, avec son module obligatoire « Framework ».
  const CTL_ID = 317269;   // identifiant CurseForge de Controllable
  ITEMS.mod_controllable = { id: "mod_controllable", type: "tool", name: "Mode manette (Controllable)", desc: "Joue à Minecraft avec une manette : le launcher installe le mod Controllable (et son module Framework) en un clic dans tes instances Fabric ou NeoForge 26.x. Déblocage définitif.", rarity: "epic", price: 300 };  ITEMS.cape_import = { id: "cape_import", type: "tool", name: "Cape perso (import PNG)", desc: "Importe tes propres capes (déblocage définitif).", rarity: "rare", price: P.cape_import };

  const PERMANENT = ["cape_creeper", "theme_redstone", "theme_lapis", "boost24", "cape_import", "music_mod", "skin_menu", "mod_controllable"];
  const POOL = Object.keys(ITEMS).filter((id) => (ITEMS[id].type === "cape" || ITEMS[id].type === "theme") && !PERMANENT.includes(id) && !ITEMS[id].x);
  const TPOOL = POOL.filter((id) => ITEMS[id].type === "theme"), CPOOL = POOL.filter((id) => ITEMS[id].type === "cape");
  const SKIN_PRICE = 150;

  /* ───────────── Quêtes ───────────── */
  // m = métrique, n = objectif, r = récompense en Rix, game = validée en jeu par SolvarixSync
  const QD = [
    { id: "d_play20", t: "Session tranquille", d: "Joue 20 minutes à Minecraft", m: "play_min", n: 20, r: 10 },
    { id: "d_play45", t: "Marathon du jour", d: "Joue 45 minutes à Minecraft", m: "play_min", n: 45, r: 20 },
    { id: "d_launch", t: "C'est parti !", d: "Lance Minecraft depuis le launcher", m: "launch", n: 1, r: 5 },
    { id: "d_walk", t: "Petite balade", d: "Marche 500 blocs", m: "walk", n: 500, r: 10, game: true },
    { id: "d_mine", t: "Coup de pioche", d: "Casse 50 blocs", m: "mined", n: 50, r: 12, game: true },
    { id: "d_world", t: "Dans le monde", d: "Reste 15 minutes dans un monde", m: "world_min", n: 15, r: 8, game: true },
    { id: "d_nether", t: "Visite chez les Piglins", d: "Va dans le Nether", m: "nether", n: 1, r: 20, game: true },
  ];
  const QW = [
    { id: "w_play300", t: "Joueur assidu", d: "Joue 5 heures cette semaine", m: "play_min", n: 300, r: 80 },
    { id: "w_walk", t: "Grand voyageur", d: "Marche 5 000 blocs", m: "walk", n: 5000, r: 60, game: true },
    { id: "w_mine", t: "Mineur de la semaine", d: "Casse 500 blocs", m: "mined", n: 500, r: 70, game: true },
    { id: "w_nether", t: "Expédition infernale", d: "Va dans le Nether", m: "nether", n: 1, r: 50, game: true },
    { id: "w_end", t: "Jusqu'au bout", d: "Va dans l'End", m: "end", n: 1, r: 100, game: true },
    { id: "w_launch5", t: "Retour au jeu", d: "Lance Minecraft 5 fois", m: "launch", n: 5, r: 40 },
    { id: "w_login5", t: "Toujours fidèle", d: "Connecte-toi 5 jours dans la semaine", m: "login", n: 5, r: 30 },
  ];
  const QA = [
    { id: "a_walk", t: "Marcheur infatigable", d: "Marche 50 000 blocs au total", m: "walk", n: 50000, r: 150, game: true },
    { id: "a_mine", t: "Mineur acharné", d: "Casse 5 000 blocs au total", m: "mined", n: 5000, r: 150, game: true },
    { id: "a_play", t: "100 heures de jeu", d: "Joue 100 heures au total", m: "play_min", n: 6000, r: 300 },
    { id: "a_end", t: "Le Dragon t'attend", d: "Va dans l'End", m: "end", n: 1, r: 60, game: true },
    { id: "a_buy", t: "Collectionneur", d: "Fais 3 achats en boutique", m: "buy", n: 3, r: 40 },
    { id: "a_streak", t: "Série de 7 jours", d: "Connecte-toi 7 jours de suite", get: () => window.Rix.info().streak, n: 7, r: 50 },
  ];

  /* ───────────── État ───────────── */
  const dayKey = (t = Date.now()) => new Date(t).toLocaleDateString("sv-SE");
  const weekStart = (t = Date.now()) => { const d = new Date(t); d.setHours(0, 0, 0, 0); d.setDate(d.getDate() - ((d.getDay() + 6) % 7)); return d; };
  const weekKey = (t = Date.now()) => weekStart(t).toLocaleDateString("sv-SE");
  const weekIdx = (t = Date.now()) => Math.round(weekStart(t).getTime() / (7 * DAY));
  const hash = (s) => { let h = 5381; for (const c of String(s)) h = ((h << 5) + h + c.charCodeAt(0)) | 0; return h >>> 0; };
  const rng = (seed) => { let a = seed >>> 0; return () => { a = (a + 0x6D2B79F5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; };
  const shuffled = (arr, seed) => { const r = rng(seed), a = arr.slice(); for (let i = a.length - 1; i > 0; i--) { const j = Math.floor(r() * (i + 1)); [a[i], a[j]] = [a[j], a[i]]; } return a; };

  let st = { inv: [], equip: { cape: "", theme: "", skin: "" }, qd: null, qw: null, qa: { m: {}, c: {} }, skins: [], share: "", custom: "", themeMig: false };
  try { st = { ...st, ...(JSON.parse(localStorage.getItem(KEY)) || {}) }; } catch { /* repart de zéro */ }
  st.equip = { cape: "", theme: "", skin: "", ...(st.equip || {}) };
  if (!Array.isArray(st.skins)) st.skins = [];
  const save = () => { try { localStorage.setItem(KEY, JSON.stringify(st)); } catch {} };

  // Ancienne couleur personnalisée des paramètres, gardée comme un thème possédé.
  function ensureCustom() {
    if (!/^#[0-9a-f]{6}$/i.test(st.custom || "")) return;
    THEMES.perso = { n: "Couleur perso", c: mkPal(st.custom), r: "common", p: 0, d: "La couleur que tu avais choisie dans les paramètres." };
    ITEMS.theme_perso = { id: "theme_perso", type: "theme", key: "perso", name: THEMES.perso.n, desc: THEMES.perso.d, rarity: "common", price: 0 };
  }
  ensureCustom();
  // Skins de joueurs achetés (un par semaine) : leurs fiches restent dans l'inventaire.
  const skinItem = (s) => (ITEMS[s.id] = { id: s.id, type: "skin", key: s.file, file: s.file, model: s.model, pseudo: s.name, week: s.week, name: "Skin de " + s.name, desc: "Skin de la semaine du " + s.week + ".", rarity: "epic", price: SKIN_PRICE });
  st.skins.forEach(skinItem);

  function periods() {
    const dk = dayKey(), wk = weekKey();
    if (!st.qd || st.qd.key !== dk) st.qd = { key: dk, ids: shuffled(QD.map((q) => q.id), hash("d" + dk)).slice(0, 3), m: {}, c: {} };
    if (!st.qw || st.qw.key !== wk) st.qw = { key: wk, ids: shuffled(QW.map((q) => q.id), hash("w" + wk)).slice(0, 3), m: {}, c: {} };
    if (!st.qa) st.qa = { m: {}, c: {} };
  }

  function bump(m, n) {
    periods();
    for (const b of [st.qd, st.qw, st.qa]) b.m[m] = (b.m[m] || 0) + n;
    save(); refresh();
  }
  window.addEventListener("sx-metric", (e) => bump(e.detail.m, e.detail.n));
  listen("quest-metric", ({ payload }) => { if (payload?.m && payload.n > 0) bump(String(payload.m), Number(payload.n)); });
  listen("game-started", () => bump("launch", 1));

  /* ───────────── Sélection hebdomadaire ───────────── */
  // 3 couleurs de launcher + 3 capes par semaine (on évite celles de la semaine d'avant tant qu'il en reste d'autres).
  function picks(wi, exclude = []) {
    const take = (pool, n, salt) => {
      const order = shuffled(pool, wi * 7919 + salt);
      return order.filter((id) => !exclude.includes(id)).concat(order.filter((id) => exclude.includes(id))).slice(0, n);
    };
    const all = take(TPOOL, 3, 13).concat(take(CPOOL, 3, 29));
    const feat = all.find((id) => ["epic", "legendary"].includes(ITEMS[id].rarity)) || all[0];
    return [feat, ...all.filter((id) => id !== feat)];
  }
  const slate = () => { const w = weekIdx(); return picks(w, picks(w - 1)); };
  /* Fonction SolvarixSync rare : certaines semaines seulement (environ une sur trois), une seule à la fois, jamais une que tu as déjà. */
  function rareFx(wi = weekIdx()) {
    if (rng(hash("fx" + wi))() > 0.34) return null;
    return shuffled(FX.filter(fxInSeason), hash("fxp" + wi)).find((id) => !owned(id)) || null;
  }
  const nextWeek = () => { const d = weekStart(); d.setDate(d.getDate() + 7); return d.getTime(); };
  const nextDay = () => { const d = new Date(); d.setHours(24, 0, 0, 0); return d.getTime(); };
  const dur = (ms) => { const m = Math.max(0, Math.floor(ms / MIN)); const d = Math.floor(m / 1440), h = Math.floor((m % 1440) / 60); return d ? `${d} j ${h} h` : h ? `${h} h ${m % 60} min` : `${m % 60} min`; };

  /* ───────────── Visuels (cape dessinée en pixels, aperçu de thème) ───────────── */
  const capeCache = {}, artImg = {}, artEly = {};
  /* Illustrations générées avec Gemini : ui/capes_gemini/<clé>.png (dos de cape, ratio 5:8). Si le fichier existe il remplace le dessin en pixels. */
  function loadArt(k) {
    if (k in artImg) return Promise.resolve(artImg[k]);
    return new Promise((res) => {
      const im = new Image(), ey = new Image();
      ey.onload = () => { artEly[k] = ey; delete capeCache[k]; };
      ey.onerror = () => { artEly[k] = null; };
      ey.src = `capes_gemini/${k}_elytra.png`;                      // texture d'ailes dédiée (optionnelle)
      const fin = (v) => { artImg[k] = v; delete capeCache[k]; delete prevCache[k]; const w = () => (ey.complete ? res(v) : setTimeout(w, 20)); w(); };
      im.onload = () => fin(im);
      im.onerror = () => fin(null);
      im.src = `capes_gemini/${k}.png`;
    });
  }
  /* Cape finale 256x128 (x4) : dos 10x16 en (1,1), élytres 10x20 en (24,2) et (36,2) — les ailes reprennent le motif + un liseré. */
  function capeCanvas(k) {
    const base = capeBase(k), S = 4, cv = document.createElement("canvas"); cv.width = 64 * S; cv.height = 32 * S;
    const g = cv.getContext("2d"); g.imageSmoothingEnabled = false; g.drawImage(base, 0, 0, 64 * S, 32 * S);
    const s = CAPES[k], art = artImg[k];
    const back = document.createElement("canvas"); back.width = 10 * S; back.height = 16 * S;
    const b = back.getContext("2d");
    if (art) { b.imageSmoothingEnabled = true; b.imageSmoothingQuality = "high"; b.drawImage(art, 0, 0, back.width, back.height); }
    else { b.imageSmoothingEnabled = false; b.drawImage(base, 1, 1, 10, 16, 0, 0, back.width, back.height); }
    g.imageSmoothingEnabled = false; g.drawImage(back, 1 * S, 1 * S);
    for (const wx of [24, 36]) {                                   // ailes d'élytres : motif étiré sur 10x20 + bordure
      if (artEly[k]) { g.imageSmoothingEnabled = true; g.imageSmoothingQuality = "high"; g.drawImage(artEly[k], wx * S, 2 * S, 10 * S, 20 * S); g.imageSmoothingEnabled = false; continue; }
      g.drawImage(back, 0, 0, back.width, back.height, wx * S, 2 * S, 10 * S, 20 * S);
      g.fillStyle = s.edge; g.fillRect(wx * S, 2 * S, 10 * S, S); g.fillRect(wx * S, 21 * S, 10 * S, S); g.fillRect(wx * S, 2 * S, S, 20 * S); g.fillRect((wx + 9) * S, 2 * S, S, 20 * S);
    }
    g.fillStyle = s.edge; g.fillRect(22 * S, 2 * S, 2 * S, 20 * S); g.fillRect(34 * S, 2 * S, 2 * S, 20 * S); g.fillRect(24 * S, 0, 10 * S, 2 * S); g.fillRect(34 * S, 0, 10 * S, 2 * S);
    return cv;
  }
  function capeBase(k) {
    const s = CAPES[k], cv = document.createElement("canvas"); cv.width = 64; cv.height = 32;
    const g = cv.getContext("2d"), px = (x, y, c) => { g.fillStyle = c; g.fillRect(x, y, 1, 1); };
    const shade = (hex, a) => { const n = parseInt(hex.slice(1), 16); const f = (v) => Math.max(0, Math.min(255, v + a)); return `rgb(${f(n >> 16)},${f((n >> 8) & 255)},${f(n & 255)})`; };
    for (let y = 0; y < 32; y++) for (let x = 0; x < 64; x++) px(x, y, ((x * 7 + y * 13 + ((x * y) % 5)) % 6 === 0) ? shade(s.base, -22) : s.base);
    for (let y = 1; y < 17; y++) for (let x = 12; x < 22; x++) px(x, y, shade(s.base, -40));               // intérieur de la cape
    for (let y = 1; y < 17; y++) for (let x = 1; x < 11; x++) {                                           // dos de la cape
      const edge = x === 1 || x === 10 || y === 1 || y === 16;
      px(x, y, edge ? s.edge : (((x * 7 + y * 13 + ((x * y) % 5)) % 6 === 0) ? shade(s.base, -22) : s.base));
    }
    EMB[s.emb].forEach((row, j) => [...row].forEach((ch, i) => { if (ch !== ".") px(2 + i, 5 + j, PAL[ch]); }));
    return cv;
  }
  function capeData(k) {                                                                              // PNG HD 256x128 envoyé à Minecraft
    const src = capeCache[k] || (capeCache[k] = capeCanvas(k));
    return src.toDataURL("image/png");
  }
  const prevCache = {};
  function capePreview(k) {                                                                           // dos de la cape (10x16)
    if (prevCache[k]) return prevCache[k];
    const src = capeCache[k] || (capeCache[k] = capeCanvas(k)), o = document.createElement("canvas"); o.width = 160; o.height = 256;   // aperçu net (plus le 10x16 flou)
    const g = o.getContext("2d");
    if (artImg[k]) { g.imageSmoothingEnabled = true; g.imageSmoothingQuality = "high"; g.drawImage(artImg[k], 0, 0, 160, 256); }
    else { g.imageSmoothingEnabled = false; g.drawImage(src, 4, 4, 40, 64, 0, 0, 160, 256); }
    return (prevCache[k] = o.toDataURL("image/png"));
  }
  setTimeout(() => Promise.all(Object.keys(CAPES).map(loadArt)).then((r) => { if (r.some(Boolean) && typeof render === "function") render(); }), 0);
  /* Aperçu de face d'un skin (tête, torse, bras, jambes + second calque) dessiné depuis la texture 64x64 ou 64x32. */
  const skinPrev = {};
  function skinFront(src, model) {
    return new Promise((res) => {
      const im = new Image();
      im.onerror = () => res("");
      im.onload = () => {
        const modern = im.height >= 64, slim = model === "slim", aw = slim ? 3 : 4;
        const cv = document.createElement("canvas"); cv.width = 16; cv.height = 32;
        const g = cv.getContext("2d"); g.imageSmoothingEnabled = false;
        const part = (sx, sy, w, h, dx, dy, flip) => {
          if (!flip) return g.drawImage(im, sx, sy, w, h, dx, dy, w, h);
          g.save(); g.translate(dx + w, dy); g.scale(-1, 1); g.drawImage(im, sx, sy, w, h, 0, 0, w, h); g.restore();
        };
        part(8, 8, 8, 8, 4, 0); part(20, 20, 8, 12, 4, 8); part(44, 20, aw, 12, 4 - aw, 8); part(4, 20, 4, 12, 4, 20);
        if (modern) { part(36, 52, aw, 12, 12, 8); part(20, 52, 4, 12, 8, 20); } else { part(44, 20, aw, 12, 12, 8, true); part(4, 20, 4, 12, 8, 20, true); }
        part(40, 8, 8, 8, 4, 0);                                    // casque / chapeau
        if (modern) { part(20, 36, 8, 12, 4, 8); part(4, 36, 4, 12, 4, 20); part(4, 52, 4, 12, 8, 20); part(44, 36, aw, 12, 4 - aw, 8); part(52, 52, aw, 12, 12, 8); }
        const o = document.createElement("canvas"); o.width = 128; o.height = 256;
        const h = o.getContext("2d"); h.imageSmoothingEnabled = false; h.drawImage(cv, 0, 0, 128, 256);
        res(o.toDataURL("image/png"));
      };
      im.src = src;
    });
  }
  const makePrev = (it, src) => skinFront(src, it.model).then((u) => { if (u) { skinPrev[it.id] = u; render?.(); } });
  const art = (it) => {
    if (it.type === "skin") return skinPrev[it.id] ? `<img src="${skinPrev[it.id]}" alt="" class="sh-skin">` : '<div class="sh-glyph">?</div>';
    if (it.type === "cape") return `<img src="${capePreview(it.key)}" alt="" class="sh-cape">`;
    if (it.type === "theme") { const c = THEMES[it.key].c; return `<div class="sh-theme"><i style="background:${c[0]}"></i><i style="background:${c[1]}"></i><i style="background:${c[2]}"></i><i style="background:${c[3]}"></i><b style="background:${c[0]};color:${c[4]}">JOUER</b></div>`; }
    if (ICON_IDS.has(it.id)) return `<img src="icons/${it.id}.png" alt="" class="sh-icon">`;
    const glyph = { music_mod: "♪", skin_menu: "☺", fx_snow: "❄", fx_lights: "✦", fx_dash: "▤", fx_hearts: "♥", fx_petals: "✿", fx_fireflies: "✧", fx_leaves: "❦", fx_bats: "⋀", fx_webs: "✳", mod_controllable: "🎮" }[it.id] || { boost: "⚡", tool: "📁" }[it.type] || "★";
    return `<div class="sh-glyph">${glyph}</div>`;
  };

  /* ───────────── Possession / achat / équipement ───────────── */
  const owned = (id) => { const it = ITEMS[id]; return it.type === "cape" || it.type === "theme" ? st.inv.includes(id) : it.type === "skin" ? st.skins.some((s) => s.id === id) : it.type === "tool" ? window.Rix.owns(id) : false; };

  /* Thèmes : la couleur du launcher est le réglage « theme » (config), partagé avec les paramètres ; la boutique ne fait que dire lesquelles tu possèdes. */
  const SX = () => window.Solvarix;
  const curTheme = () => SX().opt("theme", "minecraft");
  const themePalette = (k) => (THEMES[k] && st.inv.includes("theme_" + k) ? THEMES[k].c : null);
  const ownedThemes = () => st.inv.filter((id) => ITEMS[id]?.type === "theme").map((id) => [ITEMS[id].key, ITEMS[id].name.replace(/^Thème /, ""), THEMES[ITEMS[id].key].c[0]]);
  async function setTheme(k) { await SX().setOpt("theme", k); SX().applyTheme(); SX().renderSettings(); }
  function syncEquip() { const k = curTheme(); st.equip.theme = themePalette(k) ? "theme_" + k : ""; refresh(); }
  // Une seule fois : les couleurs choisies dans les anciens paramètres passent dans l'inventaire.
  function migrateTheme() {
    if (st.themeMig || !SX().S?.cfg) return;
    st.themeMig = true;
    const k = curTheme(), shopEq = st.equip.theme && st.equip.theme.replace(/^theme_/, "");
    let next = k;
    if (k === "custom") {
      const c = SX().opt("theme_color", "");
      if (/^#[0-9a-f]{6}$/i.test(c) && c.toLowerCase() !== "#a8e10c") { st.custom = c.toLowerCase(); ensureCustom(); if (!st.inv.includes("theme_perso")) st.inv.push("theme_perso"); next = "perso"; }
      else next = "minecraft";
    } else if (k !== "minecraft") {
      if (THEMES[k]) { if (!st.inv.includes("theme_" + k)) st.inv.push("theme_" + k); } else next = "minecraft";
    }
    if (shopEq && st.inv.includes("theme_" + shopEq)) next = shopEq;       // la couleur de la boutique passait avant celle des paramètres
    save();
    if (next !== k) SX().setOpt("theme", next).catch(() => {});
  }

  function confirmBuy(it) {
    return new Promise((resolve) => {
      document.querySelector(".pmov")?.remove();
      const rar = RAR[it.rarity], ov = document.createElement("div"); ov.className = "pmov";
      ov.innerHTML = `<div class="pmbox glass" style="width:min(420px,100%)"><h3>Acheter « ${esc(it.name)} » ?</h3>
        <div class="sh-art sh-modal-art" style="--rc:${rar.c}">${art(it)}</div>
        <p class="muted small">${esc(it.desc)}</p>
        <p><b style="color:${rar.c}">${rar.n}</b> · <img src="rix.png" alt="" class="sh-coin"> <b>${window.Rix.isDev() ? "Gratuit (dev)" : it.price + " Rix"}</b></p>
        <div class="btns end" style="margin-top:12px"><button data-a="no">Annuler</button><button class="primary" data-a="ok">Acheter</button></div></div>`;
      document.body.append(ov);
      const done = (v) => { ov.remove(); resolve(v); };
      ov.querySelector('[data-a="ok"]').onclick = () => done(true);
      ov.querySelector('[data-a="no"]').onclick = () => done(false);
      ov.addEventListener("click", (e) => { if (e.target === ov) done(false); });
    });
  }

  // Range la cape dans les capes perso du launcher sans changer celle que tu portes ; la met dans l'inventaire.
  async function deliverCape(id, it) {
    const prev = window.Solvarix.S?.cfg?.custom_cape || {};
    await call("cape_custom_save_png", { file: `shop_${id}.png`, name: it.name, data: (await loadArt(it.key), capeData(it.key)) });   // sélectionne la cape...
    if (prev.file) { if (prev.enabled) await call("cape_custom_select", { file: prev.file }); else await call("cape_custom_off"); }   // ...on garde donc celle que tu portais
    st.inv.push(id);
  }
  async function buy(id) {
    const it = ITEMS[id]; if (!it || owned(id)) return;
    if (!window.Rix.canPay(it.price)) return toast(`Il te manque ${it.price - window.Rix.balance()} Rix pour « ${it.name} ».`);
    if (!(await confirmBuy(it))) return;
    if (!window.Rix.pay(it.price, it.name)) return toast("Achat impossible : solde insuffisant.");
    try {
      if (it.type === "cape") await deliverCape(id, it);
      else if (it.type === "theme") st.inv.push(id);
      else if (it.type === "skin") {
        await call("skin_save_png", { file: it.file, data: it.data, variant: it.model });          // rangé avec tes skins, sans être équipé
        st.skins.push({ id, name: it.pseudo, file: it.file, model: it.model, week: it.week });
      }
      else if (it.type === "boost") window.Rix.extendBoost(DAY);
      else if (it.type === "tool") window.Rix.own(id);
    } catch (e) {
      window.Rix.grant(window.Rix.isDev() ? 0 : it.price, "remboursement : " + it.name);
      return toast("Achat annulé (remboursé) : " + e, "err");
    }
    window.Rix.trial.add(id);                       // acheté pendant le mode développeur d'une semaine : retiré à la fin
    save(); bump("buy", 1);
    if (it.type === "skin") loadSkinData();
    toast(`« ${it.name} » ajouté${["cape", "theme", "skin"].includes(it.type) ? " à ton inventaire" : ""} !`, "ok");
  }

  async function equip(id) {
    const it = ITEMS[id]; if (!it || !(it.type === "skin" ? owned(id) : st.inv.includes(id))) return;
    if (it.type === "theme") {
      try { await setTheme(it.key); st.equip.theme = id; save(); refresh(); toast(`${it.name} activé`, "ok"); }
      catch (e) { toast("Impossible de changer le thème : " + e, "err"); }
      return;
    }
    if (it.type === "skin") {
      try { await call("skin_apply", { file: it.file, variant: it.model }); st.equip.skin = id; refresh(); loadSkinData(); toast(`Skin de ${it.pseudo} appliqué`, "ok"); }
      catch (e) { /* call() a déjà affiché l'erreur */ }
      return;
    }
    try {
      await call("cape_custom_save_png", { file: `shop_${id}.png`, name: it.name, data: (await loadArt(it.key), capeData(it.key)) });   // recrée le fichier s'il a été supprimé
      await call("cape_custom_select", { file: `shop_${id}.png` });
      st.equip.cape = id; save();
      const S = window.Solvarix.S; if (S?.cfg) S.cfg.custom_cape = { file: `shop_${id}.png`, enabled: true };
      refresh();
      toast(`${it.name} équipée (appliquée au prochain lancement de Minecraft)`, "ok");
    } catch (e) { toast("Impossible d'équiper la cape : " + e, "err"); }
  }
  // Compte développeur : retire un article de l'inventaire (pour retester l'achat, ou faire le ménage).
  async function removeItem(id) {
    const it = ITEMS[id]; if (!it || !window.Rix.realDev()) return;
    if (it.type === "tool") window.Rix.disown(id);
    else {
      st.inv = st.inv.filter((x) => x !== id);
      if (st.equip[it.type] === id) {
        st.equip[it.type] = "";
        if (it.type === "theme") await setTheme("minecraft").catch(() => {});
        else { try { await call("cape_custom_select", { file: "solvarix_cape.png" }); const S = window.Solvarix.S; if (S?.cfg) S.cfg.custom_cape = { file: "solvarix_cape.png", enabled: true }; } catch {} }
      }
    }
    save(); refresh(); toast(`« ${it.name} » retiré de l'inventaire`, "ok");
  }
  async function unequipTheme() {
    try { await setTheme("minecraft"); st.equip.theme = ""; save(); refresh(); toast("Thème par défaut rétabli", "ok"); }
    catch (e) { toast("Impossible de changer le thème : " + e, "err"); }
  }

  /* ───────────── Skin de la semaine (joueur du launcher) ───────────── */
  let wk = null, wkLoading = false, mySkins = [];
  async function loadSkinData() {
    try {
      const l = await window.Solvarix.invoke("skins_list");
      mySkins = l.filter((s) => !s.file.startsWith("shop_"));
      for (const s of st.skins) { const f = l.find((x) => x.file === s.file); if (f && ITEMS[s.id]) makePrev(ITEMS[s.id], f.data); }
    } catch { /* pas de liste : tant pis pour les aperçus */ }
    if (wkLoading) return;
    wkLoading = true;
    try {
      const w = await window.Solvarix.invoke("skin_week");
      if (w && !w.empty && w.skin) {
        const id = "skin_" + w.week;
        wk = ITEMS[id] = { id, type: "skin", file: "shop_skin_" + w.week + ".png", model: w.model, pseudo: w.name, week: w.week, data: w.skin, name: "Skin de " + w.name, desc: "Le skin d'un joueur du launcher, en vente jusqu'à lundi.", rarity: "epic", price: SKIN_PRICE };
        makePrev(wk, w.skin);
      } else wk = null;
    } catch { wk = null; }
    wkLoading = false;
    refresh();
  }
  function sharePanel() {
    const body = st.share
      ? `<p>Ton skin « ${esc(st.share.replace(/\.png$/, ""))} » est partagé : il peut devenir le skin de la semaine, avec ton pseudo. <button data-act="unshare">Ne plus partager</button></p>`
      : mySkins.length
        ? `<select id="shShareSel">${mySkins.map((s) => `<option value="${esc(s.file)}">${esc(s.file.replace(/\.png$/, ""))}</option>`).join("")}</select> <button data-act="share">Partager mon skin</button>`
        : '<p class="muted small">Importe un skin dans le launcher pour pouvoir le partager.</p>';
    return `<div class="sh-sec"><h3>Ton skin en boutique</h3><span class="muted small">Chaque lundi, le skin d'un joueur du launcher est mis en vente avec son pseudo.</span></div><div class="sh-share">${body}</div>`;
  }
  async function shareSkin(on) {
    const file = on ? sec.querySelector("#shShareSel")?.value : "";
    if (on && !file) return;
    try {
      await call("skin_share", { enable: on, file: file || "" });
      st.share = on ? file : ""; save(); refresh();
      toast(on ? "Ton skin est partagé." : "Ton skin n'est plus partagé.", "ok");
    } catch { /* call() a déjà affiché l'erreur */ }
  }

  /* ───────────── Interface ───────────── */
  let tab = "feat", sec = null;
  const extraTabs = [];      // { id, label, visible(), view(), onAct(act, dataset) } ajoutés par d'autres modules (advent.js)
  const coin = '<img src="rix.png" alt="" class="sh-coin">';

  function card(id, big, removable) {
    const it = ITEMS[id], rar = RAR[it.rarity], has = owned(id), dev = window.Rix.isDev();
    const TYPE = { cape: "Cape", theme: "Thème", skin: "Skin", boost: "Boost", tool: "Fonction" }[it.type];
    let btn;
    if (has) btn = ["cape", "theme", "skin"].includes(it.type)
      ? (st.equip[it.type] === id ? '<button disabled>Équipé</button>' : `<button data-act="equip" data-id="${id}">${it.type === "skin" ? "Appliquer" : "Équiper"}</button>`)
      : '<button disabled>Possédé</button>';
    else btn = `<button class="primary" data-act="buy" data-id="${id}"${!window.Rix.canPay(it.price) ? ' title="Pas assez de Rix"' : ""}>${coin} ${dev ? "Gratuit" : it.price}</button>`;
    if (removable && has && window.Rix.realDev()) btn += ` <button data-act="remove" data-id="${id}" title="Compte développeur : retire cet article de ton inventaire">Retirer</button>`;
    let extra = "";
    if (it.type === "boost" && window.Rix.boostLeft()) extra = `<div class="sh-tag ok">Actif : ${dur(window.Rix.boostLeft())}</div>`;
    if (fxTag(id)) extra = `<div class="sh-tag${fxInSeason(id) ? " ok" : ""}">${esc(fxTag(id))}</div>`;
    return `<div class="sh-card${big ? " big" : ""}" style="--rc:${rar.c}">
      <div class="sh-ribbon" style="background:${rar.c}">${rar.n}</div>
      <div class="sh-art">${art(it)}</div>
      <div class="sh-meta"><span class="sh-type">${TYPE}</span>${extra}</div>
      <div class="sh-name">${esc(it.name)}</div>
      <div class="sh-desc muted small">${esc(it.desc)}</div>
      <div class="sh-buy">${btn}</div></div>`;
  }

  function rareView() {
    const id = rareFx(); if (!id) return "";
    return `<div class="sh-sec"><h3>Rare : fonction SolvarixSync</h3><span class="muted small">Ça n'arrive pas souvent : encore <b data-timer="week">${dur(nextWeek() - Date.now())}</b></span></div><div class="sh-grid">${card(id)}</div>`;
  }
  function viewFeat() {
    const ids = slate();
    return `<div class="sh-sec"><h3>À la une cette semaine</h3><span class="muted small">Se renouvelle dans <b data-timer="week">${dur(nextWeek() - Date.now())}</b> (lundi 00h00)</span></div>
      <div class="sh-grid sh-feat">${card(ids[0], true)}${ids.slice(1).map((id) => card(id)).join("")}${wk ? card(wk.id) : ""}</div>
      ${rareView()}${sharePanel()}<p class="muted small" style="margin-top:12px">Les articles de la semaine disparaissent à la rotation, mais ce que tu as acheté reste à toi pour toujours.</p>`;
  }
  function viewPerm() {
    return `<div class="sh-sec"><h3>Toujours disponible</h3><span class="muted small">Ces articles ne partent jamais de la boutique.</span></div>
      <div class="sh-grid">${PERMANENT.map((id) => card(id)).join("")}</div>`;
  }

  function qval(q, b) { return q.get ? q.get() : (b.m[q.m] || 0); }
  function qrow(q, b, scope) {
    const v = Math.min(qval(q, b), q.n), done = v >= q.n, got = !!b.c[q.id], pct = Math.round((v / q.n) * 100);
    const act = got ? '<button disabled>Récupérée</button>' : done ? `<button class="primary" data-act="claim" data-scope="${scope}" data-id="${q.id}">Récupérer</button>` : '<button disabled>En cours</button>';
    return `<div class="sh-q${done ? " done" : ""}${got ? " got" : ""}">
      <div class="sh-qmain"><div class="sh-qt">${esc(q.t)} <span class="sh-tag">${q.game ? "En jeu" : "Launcher"}</span></div>
        <div class="muted small">${esc(q.d)}</div>
        <div class="sh-bar"><i style="width:${pct}%"></i></div><div class="muted small">${Math.min(v, q.n).toLocaleString("fr-FR")} / ${q.n.toLocaleString("fr-FR")}</div></div>
      <div class="sh-qr">${coin} <b>+${q.r}</b></div><div class="sh-qa">${act}</div></div>`;
  }
  function viewQuests() {
    periods();
    const d = st.qd.ids.map((id) => QD.find((q) => q.id === id)), w = st.qw.ids.map((id) => QW.find((q) => q.id === id));
    return `<p class="muted small">Les quêtes « En jeu » sont validées par SolvarixSync : lance Minecraft depuis le launcher.</p>
      <div class="sh-sec"><h3>Quêtes du jour</h3><span class="muted small">Nouvelles quêtes dans <b data-timer="day">${dur(nextDay() - Date.now())}</b></span></div>
      <div class="sh-qs">${d.map((q) => qrow(q, st.qd, "d")).join("")}</div>
      <div class="sh-sec"><h3>Quêtes de la semaine</h3><span class="muted small">Nouvelles quêtes dans <b data-timer="week">${dur(nextWeek() - Date.now())}</b></span></div>
      <div class="sh-qs">${w.map((q) => qrow(q, st.qw, "w")).join("")}</div>
      <div class="sh-sec"><h3>Succès</h3><span class="muted small">Une seule fois</span></div>
      <div class="sh-qs">${QA.map((q) => qrow(q, st.qa, "a")).join("")}</div>`;
  }

  // Effets de SolvarixSync possédés (actifs ou en veille selon la saison) et installation du mod manette.
  function fxSection() {
    const R = window.Rix, mine = FX.filter((id) => owned(id)), ctl = owned("mod_controllable");
    if (!mine.length && !ctl) return "";
    const rows = mine.map((id) => {
      const it = ITEMS[id], s = R.seasonsOf(id), on = R.fxActive(id);
      return `<div class="sh-fxrow"><div><b>${esc(it.name)}</b><div class="muted small">${s.length ? esc(fxTag(id)) + " · " + R.fxRange(id) : "Toute l'année"}</div></div><span class="sh-tag${on ? " ok" : ""}">${on ? "Actif" : "En veille"}</span></div>`;
    }).join("");
    return `<h4>Fonctions SolvarixSync</h4>${rows ? `<div class="sh-fxlist">${rows}</div>` : ""}${ctl ? ctlPanel() : ""}`;
  }
  function ctlPanel() {
    const insts = window.Solvarix.S?.cfg?.instances || [];
    const okInst = (i) => ["fabric", "neoforge"].includes(String(i.loader || "").toLowerCase()) && /^26\./.test(String(i.mc_version || ""));
    const rows = insts.map((i) => `<div class="sh-fxrow"><div><b>${esc(i.name)}</b><div class="muted small">${esc(i.mc_version)} · ${esc(i.loader)}</div></div>${okInst(i) ? `<button class="primary" data-act="ctl-install" data-inst="${esc(i.name)}">${(st.ctl || {})[i.name] ? "Réinstaller / mettre à jour" : "Installer"}</button>` : `<span class="muted small">Fabric ou NeoForge 26.x requis</span>`}</div>`).join("");
    return `<div class="sh-ctl"><h5>🎮 Mode manette : Controllable</h5><p class="muted small">Joue avec une manette (Xbox, PlayStation, Switch...) : menus, inventaire et visée s'adaptent. L'installation ajoute aussi son module obligatoire « Framework ».</p>${rows || `<p class="muted small">Crée d'abord une instance.</p>`}</div>`;
  }
  async function ctlInstall(name) {
    if (!name) return;
    toast(`Installation de Controllable dans « ${name} »...`, "info");
    try {
      const f = await call("cf_install", { name, pid: CTL_ID, kind: "mod" });
      (st.ctl ||= {})[name] = true; save(); render();
      toast("Mode manette installé :\n" + f.join("\n"), "ok", 6000);
    } catch { /* l'erreur est déjà affichée par call() */ }
  }
  // Mods de manette : seul « Mode manette » (Controllable) de la Boutique est proposé. Les autres sont retirés des recherches (Modrinth / CurseForge) et des recommandations.
  const PAD_SLUGS = new Set(["controllable", "controlify", "midnightcontrols", "midnight-controls", "controller-support", "controllersupport", "controller-support-fabric", "joypad", "joypad-support", "legacy4j", "gamepad-support", "gamepad", "gamepadmod"]);
  const PAD_TEXT = /(gamepad|joypad|joystick|game ?controllers?|controller support|support(?:s|ed)? (?:for )?(?:a )?(?:game ?)?controllers?|controllers? (?:is|are) supported|controller input|manette|dualsense|dualshock|joy-?con|xbox controller|playstation controller|play(?:ing)? with (?:a )?controller)/i;
  const isPadMod = (h) => !!h && (PAD_SLUGS.has(String(h.slug || "").toLowerCase()) || Number(h.project_id || h.id) === CTL_ID || PAD_TEXT.test(`${h.title || ""} ${h.description || ""} ${h.summary || ""}`));
  // Controllable est un déblocage de la boutique : les autres chemins d'installation du launcher (recherche de mods, lien) le refusent tant qu'il n'est pas acheté.
  function guardPaid(src, pid, url) {
    const slug = (String(url || "").match(/\/(?:mod|mc-mods)\/([a-z0-9._-]+)/i) || [])[1]?.toLowerCase();
    if (slug && PAD_SLUGS.has(slug) && slug !== "controllable") { toast("Pour jouer à la manette, utilise le « Mode manette » de la Boutique : les autres mods de manette ne sont pas proposés ici.", "info", 7000); return true; }
    const isCtl = (src === "cf" && Number(pid) === CTL_ID) || slug === "controllable";
    if (!isCtl || owned("mod_controllable") || window.Rix.isDev()) return false;
    toast("Controllable (mode manette) se débloque dans la Boutique, onglet « Toujours disponible ».", "info", 6000);
    return true;
  }
  function viewInv() {
    const caps = st.inv.filter((id) => ITEMS[id]?.type === "cape"), thm = st.inv.filter((id) => ITEMS[id]?.type === "theme");
    const tools = window.Rix.realDev() ? ["music_mod", "skin_menu", "cape_import"].filter((id) => window.Rix.owns(id)) : [];
    const info = window.Rix.info();
    const stat = [
      window.Rix.boostLeft() ? `<div class="sh-tag ok">Boost Rix x2 actif : ${dur(window.Rix.boostLeft())}</div>` : "",
      window.Rix.trial.active() ? `<div class="sh-tag ok">⚡ Mode développeur : encore ${dur(window.Rix.trial.left())} (les achats faits pendant ce temps disparaîtront)</div>` : "",
      window.Rix.owns("music_mod") || window.Rix.isDev() ? '<div class="sh-tag ok">Lecteur de musique en jeu débloqué</div>' : "",
      window.Rix.owns("skin_menu") || window.Rix.isDev() ? '<div class="sh-tag ok">Vestiaire de skins en jeu débloqué</div>' : "",
      window.Rix.owns("cape_import") || window.Rix.isDev() ? '<div class="sh-tag ok">Import de cape perso débloqué</div>' : "",
    ].join("");
    return `<div class="sh-sec"><h3>Mon inventaire</h3><span class="muted small">Série de connexion : ${info.streak} j · Encore ${info.dayLeft} Rix gagnables en jouant aujourd'hui · Prochain Rix dans ~${info.toNext} min de jeu</span></div>
      <div class="sh-tags">${stat}</div>
      ${window.Rix.realDev() ? `<p class="muted small">Compte développeur : ${window.Rix.asPlayer() ? "mode joueur actif (achats payants, fonctions verrouillées)" : "Rix infinis, tout débloqué"}. <button data-act="asplayer">${window.Rix.asPlayer() ? "Repasser en mode développeur" : "Tester comme un joueur"}</button></p>` : ""}
      ${fxSection()}
      ${tools.length ? `<h4>Fonctions</h4><div class="sh-grid">${tools.map((id) => card(id, false, true)).join("")}</div>` : ""}
      <h4>Capes</h4>${caps.length ? `<div class="sh-grid">${caps.map((id) => card(id, false, true)).join("")}</div>` : '<p class="muted">Aucune cape achetée pour l\'instant.</p>'}
      <h4>Skins</h4>${st.skins.length ? `<div class="sh-grid">${st.skins.map((s) => card(s.id)).join("")}</div>` : '<p class="muted">Aucun skin acheté pour l\'instant.</p>'}
      <h4>Thèmes ${st.equip.theme ? '<button data-act="notheme" style="margin-left:10px">Thème par défaut</button>' : ""}</h4>${thm.length ? `<div class="sh-grid">${thm.map((id) => card(id, false, true)).join("")}</div>` : '<p class="muted">Aucun thème acheté pour l\'instant.</p>'}
      <h4>Historique récent</h4>${info.ledger.map((l) => `<div class="muted small">${new Date(l.t).toLocaleString("fr-FR")} · ${l.amount > 0 ? "+" : ""}${l.amount} · ${esc(l.reason)}</div>`).join("") || '<p class="muted">Rien pour l\'instant.</p>'}`;
  }

  // La cape équipée affichée = celle réellement active dans la config du launcher (reste juste après un redémarrage).
  function syncEquipFromCfg() {
    const cc = window.Solvarix?.S?.cfg?.custom_cape; if (!cc) return;
    const m = /^shop_(.+)\.png$/.exec(cc.file || "");
    st.equip.cape = cc.enabled && m && st.inv.includes(m[1]) ? m[1] : "";
  }
  // Bannière et phrase d'accroche de la boutique : elles suivent la saison ou l'événement en cours.
  function heroInfo() {
    const R = window.Rix, on = (s) => R.seasonActive(s);
    if (on("mcbday")) return { img: "banners/event_mcbday.jpg", sub: "Semaine d'anniversaire de Minecraft ! Une case par jour dans l'onglet Anniversaire." };
    if (on("sxbday")) return { img: "banners/event_sxbday.jpg", sub: "Semaine d'anniversaire de SolvarixLauncher ! Une case par jour dans l'onglet Anniversaire." };
    if (on("halloween")) return { img: "banners/season_halloween.jpg", sub: "C'est Halloween : chauves-souris et toiles pour tes menus Minecraft." };
    if (on("noel")) return { img: "advent_banner.jpg", sub: "C'est Noël : neige, guirlandes et le calendrier de l'Avent !" };
    if (on("valentine")) return { img: "banners/season_valentine.jpg", sub: "Saint-Valentin : des cœurs flottants pour tes menus Minecraft." };
    if (on("autumn")) return { img: "banners/season_autumn.jpg", sub: "L'automne arrive : des feuilles rousses pour tes menus Minecraft." };
    if (on("spring")) return { img: "banners/season_spring.jpg", sub: "C'est le printemps : des pétales de cerisier pour tes menus Minecraft." };
    if (on("summer")) return { img: "banners/season_summer.jpg", sub: "C'est l'été : des lucioles dorées pour tes menus Minecraft." };
    return { img: "shop_banner.jpg", sub: "Dépense tes Rix, change de style, et relève des quêtes pour en gagner plus." };
  }
  function render() {
    if (!sec) return;
    syncEquipFromCfg(); { const k = curTheme(); st.equip.theme = themePalette(k) ? "theme_" + k : ""; }
    const body = sec.querySelector("#shBody"); if (!body) return;
    const bal = sec.querySelector("#shBal"); if (bal) bal.textContent = window.Rix.balanceTxt();
    const hero = sec.querySelector(".sh-hero");
    if (hero) { const hi = heroInfo(), p = hero.querySelector("p"); hero.style.backgroundImage = `url(${hi.img})`; if (p && p.textContent !== hi.sub) p.textContent = hi.sub; }
    const xs = extraTabs.filter((x) => x.visible()), views = { feat: viewFeat, perm: viewPerm, quests: viewQuests, inv: viewInv };
    xs.forEach((x) => { views[x.id] = x.view; });
    if (!views[tab]) tab = "feat";
    sec.querySelector(".sh-tabs").innerHTML = [["feat", "◆ À la une"], ["perm", "★ Toujours disponible"], ["quests", "✔ Quêtes"], ...xs.map((x) => [x.id, x.label]), ["inv", "▣ Inventaire"]].map(([k, l]) => `<button data-tab="${k}">${l}</button>`).join("");
    sec.querySelectorAll(".sh-tabs button").forEach((b) => b.classList.toggle("on", b.dataset.tab === tab));
    const y = sec.scrollTop;
    body.innerHTML = views[tab]();
    sec.scrollTop = y;
  }
  const refresh = () => { if (sec && sec.offsetParent !== null) render(); };
  window.addEventListener("rix-changed", refresh);
  setInterval(() => { sec?.querySelectorAll("[data-timer]").forEach((e) => { e.textContent = dur((e.dataset.timer === "day" ? nextDay() : nextWeek()) - Date.now()); }); }, 30000);

  async function claim(scope, id) {
    periods();
    const b = scope === "d" ? st.qd : scope === "w" ? st.qw : st.qa, q = (scope === "d" ? QD : scope === "w" ? QW : QA).find((x) => x.id === id);
    if (!q || b.c[id] || qval(q, b) < q.n) return;
    b.c[id] = true; save();
    window.Rix.grant(q.r, "quête : " + q.t);
    toast(`Quête « ${q.t} » terminée : +${q.r} Rix`, "ok");
  }

  const css = document.createElement("style");
  css.textContent = `
  .page > header.sh-hero{position:relative;display:flex;flex-direction:column;justify-content:flex-end;align-items:flex-start;text-align:left;margin-bottom:0;gap:12px;min-height:176px;padding:18px 22px;border:3px solid #000;background-size:cover;background-position:right center;overflow:hidden;box-shadow:inset 0 0 0 2px color-mix(in srgb,var(--accent) 45%,transparent),inset 3px 3px 0 rgba(255,255,255,.14),inset -3px -3px 0 rgba(0,0,0,.5),0 6px 18px rgba(0,0,0,.45)}
  .sh-hero::before{content:"";position:absolute;inset:0;background:linear-gradient(90deg,rgba(5,9,7,.94),rgba(5,9,7,.7) 55%,rgba(5,9,7,.08))}.sh-hero>*{position:relative}
  .page > header.sh-hero h2{margin:0 0 4px;font-size:32px;color:#fff;text-shadow:3px 3px 0 #000}.sh-hero p{margin:0;max-width:420px}
  .sh-bal{display:flex;align-items:center;gap:10px;padding:8px 18px 8px 10px;background:linear-gradient(180deg,#2e2713,#15110a);border:3px solid #000;box-shadow:inset 0 0 0 2px #c9a24a,inset 3px 3px 0 rgba(255,255,255,.12),inset -3px -3px 0 rgba(0,0,0,.5);font-size:22px;color:#ffe9a3}
  .sh-bal img,.sh-coin{width:22px;height:22px;object-fit:contain;image-rendering:pixelated;vertical-align:-5px}.sh-bal img{width:34px;height:34px}
  .sh-tabs{display:flex;flex-direction:row;flex:none;overflow:visible;gap:0;margin:16px 0 6px;flex-wrap:wrap;border:3px solid #000;background:#0f1011;box-shadow:inset 2px 2px 0 rgba(255,255,255,.08),inset -2px -2px 0 rgba(0,0,0,.5)}
  .sh-tabs button{flex:1 1 auto;width:auto;justify-content:center;padding:11px 14px;border:0;border-radius:0;background:transparent;color:#c9cbd0;text-shadow:none;box-shadow:none}.sh-tabs button:hover{background:rgba(255,255,255,.07);color:#fff}
  .sh-tabs button.on{background:linear-gradient(180deg,var(--accent),var(--accent2));color:var(--on);box-shadow:inset 0 -3px 0 rgba(0,0,0,.28)}
  .sh-sec{display:flex;justify-content:space-between;align-items:center;gap:12px;flex-wrap:wrap;margin:24px 0 14px;padding-bottom:8px;border-bottom:2px solid rgba(255,255,255,.1)}.sh-sec h3{margin:0;padding-left:10px;border-left:6px solid var(--accent)}
  .sh-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(188px,1fr));gap:14px}
  .sh-feat{grid-auto-flow:dense}
  .sh-card{--rc:#a7adb4;position:relative;display:flex;flex-direction:column;gap:8px;padding:0 0 10px;background:linear-gradient(180deg,#252628,#161718);border:3px solid #000;box-shadow:inset 0 0 0 2px color-mix(in srgb,var(--rc) 65%,#000),0 6px 14px rgba(0,0,0,.4);transition:transform .15s,box-shadow .15s}
  .sh-card:hover{transform:translateY(-3px);box-shadow:inset 0 0 0 2px var(--rc),0 10px 22px rgba(0,0,0,.5),0 0 22px color-mix(in srgb,var(--rc) 45%,transparent)}
  .sh-card>:not(.sh-art):not(.sh-ribbon){margin-left:11px;margin-right:11px}
  .sh-card.big{grid-column:span 2;display:grid;grid-template-columns:minmax(0,1.1fr) minmax(0,1fr);grid-template-rows:auto auto 1fr auto;align-items:start;gap:6px 0}
  .sh-card.big>.sh-art{grid-column:1;grid-row:1/-1;height:100%;min-height:250px;border-bottom:0;border-right:3px solid #000}.sh-card.big>:not(.sh-art):not(.sh-ribbon){grid-column:2;margin-left:16px;margin-right:16px}.sh-card.big>.sh-meta{margin-top:14px}.sh-card.big>.sh-buy{align-self:end}
  .sh-ribbon{position:absolute;top:8px;left:8px;z-index:2;padding:2px 9px;font-size:11px;color:#101010;text-transform:uppercase;border:2px solid #000;box-shadow:2px 2px 0 rgba(0,0,0,.5)}
  .sh-art{position:relative;height:160px;display:flex;align-items:center;justify-content:center;border-bottom:3px solid #000;background:radial-gradient(ellipse at 50% 46%,color-mix(in srgb,var(--rc) 55%,transparent),transparent 68%),linear-gradient(180deg,color-mix(in srgb,var(--rc) 22%,#101113),#101113);overflow:hidden}
  .sh-art::after{content:"";position:absolute;left:24%;right:24%;bottom:10px;height:10px;background:radial-gradient(ellipse,rgba(0,0,0,.55),transparent 70%);pointer-events:none}
  .sh-art>*{position:relative;z-index:1}
  .sh-modal-art{height:170px;margin:8px 0;border:3px solid #000}
  .sh-cape{height:80%;image-rendering:auto;box-shadow:0 0 0 3px #000,0 6px 0 3px rgba(0,0,0,.35)}
  .sh-skin{height:92%;image-rendering:pixelated}
  .sh-theme{width:78%;display:grid;grid-template-columns:repeat(4,1fr);gap:4px}.sh-theme i{display:block;height:34px;border:2px solid #000}
  .sh-theme b{grid-column:1/-1;text-align:center;padding:6px 0;border:2px solid #000;font-weight:400}
  .sh-glyph{font-size:72px;line-height:1;color:var(--rc);text-shadow:4px 4px 0 #000}.sh-card.big .sh-glyph{font-size:120px}
  .sh-meta{display:flex;justify-content:space-between;gap:6px;align-items:center;min-height:18px}.sh-type{font-size:11px;color:var(--rc);text-transform:uppercase}
  .sh-fxlist{display:flex;flex-direction:column;gap:6px;margin-bottom:10px}.sh-fxrow{display:flex;align-items:center;justify-content:space-between;gap:12px;padding:8px 12px;background:#1b1c1e;border:2px solid #000;box-shadow:inset 0 0 0 1px rgba(255,255,255,.07)}
  .sh-ctl{margin-top:10px;padding:12px 14px;border:3px solid #000;background:linear-gradient(180deg,#1f2226,#15171a);box-shadow:inset 0 0 0 2px color-mix(in srgb,var(--accent) 55%,#000)}.sh-ctl h5{margin:0 0 4px;font-size:16px}.sh-ctl .sh-fxrow{margin-top:6px}
  .sh-icon{width:104px;height:104px;object-fit:contain;image-rendering:pixelated;filter:drop-shadow(0 5px 0 rgba(0,0,0,.5));transition:transform .15s}.sh-card:hover .sh-icon{transform:translateY(-4px) scale(1.06)}.sh-card.big .sh-icon{width:150px;height:150px}.sh-modal-art .sh-icon{width:120px;height:120px}
  .sh-name{font-size:17px;line-height:1.15}.sh-card.big .sh-name{font-size:26px}.sh-desc{flex:1}
  .sh-buy button{width:100%}
  .sh-tag{display:inline-block;padding:1px 6px;font-size:11px;background:rgba(255,255,255,.1);border:1px solid rgba(255,255,255,.18)}.sh-tag.ok{background:rgba(79,203,60,.22);border-color:#4fcb3c}
  .sh-tags{display:flex;gap:8px;flex-wrap:wrap;margin-bottom:6px}
  .sh-qs{display:flex;flex-direction:column;gap:8px}
  .sh-q{display:grid;grid-template-columns:1fr 92px 130px;align-items:center;gap:14px;padding:10px 12px;background:#202022;border:3px solid #000;box-shadow:inset 2px 2px 0 rgba(255,255,255,.12),inset -2px -2px 0 rgba(0,0,0,.45)}
  .sh-q.done{border-color:var(--accent)}.sh-q.got{opacity:.6}
  .sh-qt{font-size:15px}.sh-qr{white-space:nowrap;text-align:right}.sh-qa button{width:100%}
  .sh-bar{height:12px;margin:6px 0 2px;background:#0f0f10;border:2px solid #000;box-shadow:inset 0 0 0 1px rgba(255,255,255,.1)}.sh-bar i{display:block;height:100%;background:linear-gradient(90deg,var(--accent),var(--accent2))}
  @media(max-width:760px){.sh-q{grid-template-columns:1fr}.sh-card.big{grid-column:span 1;grid-row:span 1}.sh-card.big .sh-art{height:150px}}`;
  document.head.append(css);

  sec = registerPage({
    id: "shop", label: "Boutique", icon: "◆",
    html: `<header class="sh-hero" style="background-image:url(shop_banner.jpg)"><div><h2>Boutique</h2><p>Dépense tes Rix, change de style, et relève des quêtes pour en gagner plus.</p></div>
      <div class="sh-bal" title="Ton solde de Rix"><img src="rix.png" alt="" onerror="this.remove()"><b id="shBal">0</b><span>Rix</span></div></header>
      <nav class="sh-tabs"></nav>
      <div id="shBody"></div>`,
    init(s) {
      s.addEventListener("click", (e) => {
        const t = e.target.closest("[data-tab],[data-act]"); if (!t || !s.contains(t)) return;
        if (t.dataset.tab) { tab = t.dataset.tab; return render(); }
        const a = t.dataset.act;
        if (a === "buy") buy(t.dataset.id);
        else if (a === "equip") equip(t.dataset.id);
        else if (a === "notheme") unequipTheme();
        else if (a === "share") shareSkin(true);
        else if (a === "unshare") shareSkin(false);
        else if (a === "remove") removeItem(t.dataset.id);
        else if (a === "asplayer") { window.Rix.setAsPlayer(!window.Rix.asPlayer()); render(); }
        else if (a === "claim") claim(t.dataset.scope, t.dataset.id);
        else if (a === "ctl-install") ctlInstall(t.dataset.inst);
        else for (const x of extraTabs) if (x.onAct?.(a, t.dataset)) break;
      });
    },
    onShow() { periods(); render(); },
  });
  periods(); loadSkinData();
  setTimeout(checkTrial, 1500);        // mode développeur d'une semaine terminé pendant que le launcher était fermé
  if (SX().S?.cfg) { migrateTheme(); SX().applyTheme(); SX().renderSettings(); }     // app.js a déjà chargé la config avant nous
  // Donne un article « sans achat » (cadeau) : renvoie faux si le joueur l'a déjà.
  async function grantItem(id) {
    const it = ITEMS[id]; if (!it) return false;
    if (it.type === "cape") { if (st.inv.includes(id)) return false; try { await deliverCape(id, it); } catch { return false; } save(); refresh(); return true; }
    if (it.type === "theme") { if (st.inv.includes(id)) return false; st.inv.push(id); save(); refresh(); return true; }
    if (it.type === "tool") { if (window.Rix.owns(id)) return false; window.Rix.own(id); return true; }
    if (it.type === "boost") { window.Rix.extendBoost(DAY); return true; }
    return false;
  }
  // Fin du mode développeur d'une semaine : les articles achetés pendant ce temps disparaissent de l'inventaire.
  async function checkTrial() {
    const ids = window.Rix.trial.expired(); if (!ids) return;
    let n = 0;
    for (const id of ids) {
      const it = ITEMS[id]; if (!it) continue;
      if (it.type === "tool") { window.Rix.disown(id); n++; }
      else if (it.type === "skin") { const s = st.skins.find((x) => x.id === id); if (s) { st.skins = st.skins.filter((x) => x.id !== id); if (st.equip.skin === id) st.equip.skin = ""; n++; } }
      else if (st.inv.includes(id)) {
        st.inv = st.inv.filter((x) => x !== id); n++;
        if (it.type === "theme" && st.equip.theme === id) { st.equip.theme = ""; await setTheme("minecraft").catch(() => {}); }
        if (it.type === "cape" && st.equip.cape === id) {
          st.equip.cape = "";
          try { await call("cape_custom_select", { file: "solvarix_cape.png" }); const S = window.Solvarix.S; if (S?.cfg) S.cfg.custom_cape = { file: "solvarix_cape.png", enabled: true }; } catch { /* cape par défaut déjà là */ }
        }
      }
    }
    save(); refresh();
    toast(n ? `Ton mode développeur d'une semaine est terminé : ${n} article${n > 1 ? "s" : ""} acheté${n > 1 ? "s" : ""} pendant ce temps ${n > 1 ? "ont" : "a"} disparu de ton inventaire.` : "Ton mode développeur d'une semaine est terminé.", "ok");
  }
  setInterval(checkTrial, 30000);
  window.addEventListener("rix-changed", checkTrial);
  const addTab = (x) => { extraTabs.push(x); refresh(); };
  window.Shop = { slate, bump, migrateTheme, themePalette, ownedThemes, syncEquip, addTab, grantItem, checkTrial, guardPaid, isPadMod, ids: () => Object.keys(ITEMS), permanent: PERMANENT, item: (id) => ITEMS[id], owned, art, RAR, coin, dayKey, DAY, dur, refresh, rareFx };
})();