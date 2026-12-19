// Décorations de saison du site : mêmes saisons que le launcher, gratuites, uniquement pendant la période.
// Le calendrier vient du fichier seasons.json du dépôt GitHub (le même que celui du launcher), donc aucune
// mise en ligne n'est nécessaire pour le modifier. Le calendrier ci-dessous sert de secours hors ligne.
// Le visiteur peut les couper avec le bouton de l'en-tête (réglage gardé dans son navigateur).
(() => {
  "use strict";
  // Le même fichier sert le site et le launcher : le launcher pose window.SX_APP avant de le charger.
  const APP = !!window.SX_APP;
  const REMOTE = "https://raw.githubusercontent.com/lilyandu56/SolvarixLauncher/main/seasons.json";
  const CACHE = "sx_seasons_cache", CACHE_AT = "sx_seasons_at", PREF = "solvarix_seasons", EVERY = 6 * 3600 * 1000;
  const FX = new Set(["snow", "hearts", "confetti", "halloween", "mcbirthday", "sun", "solvarix", "easter", "thanksgiving", "fireworks", "twinkle"]);
  const SPRITES = ["hat", "pumpkin", "egg", "leaf", "cake", "star", "heart"];
  const HINT = {
    fr: "Décorations de saison : cliquer pour les activer ou les couper",
    en: "Seasonal decorations: click to turn them on or off",
    es: "Decoraciones de temporada: haz clic para activarlas o quitarlas",
    de: "Saisonale Dekoration: Klicken zum Ein- oder Ausschalten",
    pt: "Decorações sazonais: clique para ativar ou desativar",
  };
  const lang = () => { try { return APP ? (window.SXI18N?.lang() || "fr") : i18n.lang(); } catch { return "fr"; } };
  const get = (k) => { try { return localStorage.getItem(k); } catch { return null; } };
  const put = (k, v) => { try { localStorage.setItem(k, v); } catch { /* stockage indisponible */ } };

  // Date du jour. En local seulement (127.0.0.1 / localhost), ?today=AAAA-MM-JJ simule une autre date ; sur le site, c'est la vraie date.
  const NOW = () => {
    const q = new URLSearchParams(location.search).get("today");
    if (q && /^(localhost|127\.0\.0\.1)$/.test(location.hostname) && /^\d{4}-\d{2}-\d{2}$/.test(q)) {
      const [y, m, d] = q.split("-").map(Number), t = new Date();
      return new Date(y, m - 1, d, t.getHours(), t.getMinutes(), t.getSeconds());
    }
    return new Date();
  };
  const BUILTIN = [
    { id: "newyearcount", from: "12-25", to: "12-31", fx: "twinkle", countdown: "01-01", sprite: "star", colors: ["#f5d76e", "#ffffff", "#e8b923"],
      name: { fr: "Compte à rebours", en: "Countdown", es: "Cuenta atrás", de: "Countdown", pt: "Contagem regressiva" } },
    { id: "newyear", from: "01-01", to: "01-07", fx: "fireworks", sprite: "star", colors: ["#ff4d6d", "#ffd166", "#06d6a0", "#4cc9f0", "#ffffff", "#c77dff"],
      name: { fr: "Nouvel An", en: "New Year", es: "Año Nuevo", de: "Neujahr", pt: "Ano Novo" } },
    { id: "christmas", from: "12-01", to: "12-24", fx: "snow", sprite: "hat", colors: ["#ffffff", "#e6f0fa", "#bcd4ea"],
      name: { fr: "Noël", en: "Christmas", es: "Navidad", de: "Weihnachten", pt: "Natal" } },
    { id: "valentine", from: "02-07", to: "02-14", fx: "hearts", sprite: "heart", colors: ["#e8456b", "#f48fb1", "#c62850", "#ff8fab"],
      name: { fr: "Saint-Valentin", en: "Valentine's Day", es: "San Valentín", de: "Valentinstag", pt: "Dia dos Namorados" } },
    { id: "easter", from: "easter-7", to: "easter+7", fx: "easter", sprite: "egg", colors: ["#f48fb1", "#a5d6a7", "#90caf9", "#ffe082", "#ce93d8"],
      name: { fr: "Pâques", en: "Easter", es: "Pascua", de: "Ostern", pt: "Páscoa" } },
    { id: "mcbirthday", from: "05-15", to: "05-22", fx: "mcbirthday", sprite: "cake", colors: ["#7cc242", "#8b5a2b", "#7f7f7f", "#3fd6b0", "#f6d33b"],
      name: { fr: "Anniversaire de Minecraft", en: "Minecraft's birthday", es: "Cumpleaños de Minecraft", de: "Minecrafts Geburtstag", pt: "Aniversário do Minecraft" } },
    { id: "solvarixbirthday", from: "11-07", to: "11-14", fx: "solvarix", sprite: "star", colors: ["#7cc242", "#b6f26b", "#4f9a22", "#e6ffc2"],
      name: { fr: "Anniversaire de Solvarix", en: "Solvarix's birthday", es: "Cumpleaños de Solvarix", de: "Solvarix-Geburtstag", pt: "Aniversário do Solvarix" } },
    { id: "halloween", from: "10-18", to: "11-01", fx: "halloween", sprite: "pumpkin", colors: ["#120818", "#4a2a6a", "#7a3fb0", "#ff7a18", "#e8e8ff"],
      name: { fr: "Halloween", en: "Halloween", es: "Halloween", de: "Halloween", pt: "Halloween" } },
    { id: "thanksgiving", from: "thanksgiving-7", to: "thanksgiving+1", fx: "thanksgiving", sprite: "leaf", colors: ["#c8661a", "#e29a2b", "#8b4a1c", "#b8341e", "#d9a441"],
      name: { fr: "Thanksgiving", en: "Thanksgiving", es: "Acción de Gracias", de: "Erntedank", pt: "Ação de Graças" } },
  ];

  // ---- dates --------------------------------------------------------------------------------
  function easter(y) { // algorithme de Meeus/Jones/Butcher
    const a = y % 19, b = Math.floor(y / 100), c = y % 100, d = Math.floor(b / 4), e = b % 4;
    const f = Math.floor((b + 8) / 25), g = Math.floor((b - f + 1) / 3), h = (19 * a + b - d - g + 15) % 30;
    const i = Math.floor(c / 4), k = c % 4, l = (32 + 2 * e + 2 * i - h - k) % 7, m = Math.floor((a + 11 * h + 22 * l) / 451);
    const mo = Math.floor((h + l - 7 * m + 114) / 31), da = ((h + l - 7 * m + 114) % 31) + 1;
    return new Date(y, mo - 1, da);
  }
  function thanksgiving(y) { // 4e jeudi de novembre
    const first = (4 - new Date(y, 10, 1).getDay() + 7) % 7;
    return new Date(y, 10, 1 + first + 21);
  }
  const addDays = (d, n) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
  function resolve(tok, y) {
    tok = String(tok || "");
    let m;
    if ((m = /^(easter|thanksgiving)([+-]\d+)?$/.exec(tok))) return addDays(m[1] === "easter" ? easter(y) : thanksgiving(y), Number(m[2] || 0));
    if ((m = /^(\d{4})-(\d\d)-(\d\d)$/.exec(tok))) return new Date(+m[1], +m[2] - 1, +m[3]);
    if ((m = /^(\d\d)-(\d\d)$/.exec(tok))) return new Date(y, +m[1] - 1, +m[2]);
    return null;
  }
  function isActive(s, now) {
    const abs = /^\d{4}-/.test(s.from);
    for (const y of abs ? [0] : [now.getFullYear() - 1, now.getFullYear()]) {
      const a = resolve(s.from, y); let b = resolve(s.to, y);
      if (!a || !b) continue;
      if (!abs && b < a && !/^(easter|thanksgiving)/.test(s.to)) b = resolve(s.to, y + 1);
      const end = new Date(b.getFullYear(), b.getMonth(), b.getDate(), 23, 59, 59);
      if (now >= a && now <= end) return true;
    }
    return false;
  }

  // ---- calendrier (intégré + fichier distant) -----------------------------------------------
  const clean = (r) => {
    if (!r || typeof r !== "object" || typeof r.id !== "string") return null;
    const colors = (Array.isArray(r.colors) ? r.colors : []).filter((c) => /^#[0-9a-f]{3,8}$/i.test(c)).slice(0, 8);
    const name = {}; for (const k of ["fr", "en", "es", "de", "pt"]) if (typeof r.name?.[k] === "string") name[k] = r.name[k].slice(0, 40);
    return { id: r.id.slice(0, 40), off: !!r.off, from: r.from, to: r.to, fx: FX.has(r.fx) ? r.fx : "confetti",
      sprite: SPRITES.includes(r.sprite) ? r.sprite : null, colors, name };
  };
  function calendar() {
    let remote = [];
    try { remote = (JSON.parse(get(CACHE) || "{}").seasons || []).map(clean).filter(Boolean); } catch { /* cache illisible */ }
    const ids = new Set(remote.map((r) => r.id));
    const base = BUILTIN.filter((b) => !ids.has(b.id));
    const merged = remote.filter((r) => !r.off).map((r) => {
      const b = BUILTIN.find((x) => x.id === r.id) || {};
      return { ...b, ...Object.fromEntries(Object.entries(r).filter(([, v]) => v && (!Array.isArray(v) || v.length))), name: { ...(b.name || {}), ...r.name } };
    }).filter((s) => s.from && s.to);
    return [...merged, ...base]; // les événements du fichier distant passent en premier
  }
  async function refreshRemote() {
    try {
      if (Date.now() - Number(get(CACHE_AT) || 0) < EVERY) return;
      const ctl = new AbortController(); const t = setTimeout(() => ctl.abort(), 5000);
      const r = await fetch(REMOTE, { cache: "no-store", signal: ctl.signal }); clearTimeout(t);
      if (!r.ok) return;
      const j = await r.json();
      if (!Array.isArray(j.seasons)) return;
      put(CACHE, JSON.stringify({ seasons: j.seasons.slice(0, 30) })); put(CACHE_AT, String(Date.now()));
      refresh();
    } catch { /* hors ligne : on garde le calendrier connu */ }
  }

  // ---- dessin -------------------------------------------------------------------------------
  const PAL = { r: "#c62828", w: "#f5f5f5", o: "#e8731a", d: "#a84a0c", k: "#1b1b1b", g: "#4a7a2a", p: "#f48fb1", y: "#ffe082", b: "#6d4c41", c: "#f6e3b4", h: "#e8456b" };
  const BMP = {
    hat: ["........ww..", ".......wwww.", "......rrrww.", ".....rrrrr..", "....rrrrrr..", "...rrrrrrr..", "..rrrrrrrr..", "wwwwwwwwww..", "wwwwwwwwww.."],
    pumpkin: ["....gg.....", "..oooggoo..", ".ooooooooo.", "ookkoookkoo", "ooookooooo.", "ooooooooooo", "ookkkkkkkoo", ".ooooooooo.", "..ooooooo.."],
    egg: ["...pp...", "..pppp..", ".pppppp.", ".wwwwww.", "pppppppp", "yyyyyyyy", "pppppppp", ".pppppp.", "..pppp.."],
    leaf: ["....oo....", "...oooo...", "..oooooo..", ".oodoooo..", "oooodooooo", ".oooooooo.", "..oooooo..", "...oodo...", "....d.....", "....d....."],
    cake: ["....y....", "....y....", ".wwwwwww.", "wwwwwwwww", "ccccccccc", "ppppppppp", "ccccccccc", "bbbbbbbbb"],
    star: ["....y....", "....y....", "...yyy...", "yyyyyyyyy", "..yyyyy..", "..yy.yy..", ".yy...yy."],
    heart: [".hh...hh.", "hhhh.hhhh", "hhhhhhhhh", "hhhhhhhhh", ".hhhhhhh.", "..hhhhh..", "...hhh...", "....h...."],
  };
  function spriteCanvas(name, cls) {
    const rows = BMP[name]; if (!rows) return null;
    const c = document.createElement("canvas"); c.width = 12; c.height = 10; c.className = cls;
    const x = c.getContext("2d");
    rows.forEach((row, j) => [...row].forEach((ch, i) => { if (PAL[ch]) { x.fillStyle = PAL[ch]; x.fillRect(i, j, 1, 1); } }));
    return c;
  }
  const SHAPE = { hearts: [".r.r.", "rrrrr", "rrrrr", ".rrr.", "..r.."], eggs: [".x.", "xxx", "xxx", ".x."] };

  const style = document.createElement("style");
  style.textContent = APP ? "#seasonFx{position:fixed;inset:0;width:100vw;height:100vh;z-index:4;pointer-events:none}.brand{position:relative}.seasonSprite{position:absolute;left:4px;top:-9px;width:24px;height:20px;image-rendering:pixelated;pointer-events:none}" : `
#seasonFx{position:fixed;inset:0;width:100vw;height:100vh;z-index:30;pointer-events:none;}
.brand{position:relative}
.seasonSprite{position:absolute;left:-4px;top:-9px;width:24px;height:20px;image-rendering:pixelated;pointer-events:none}
.seasonbtn{display:inline-flex;align-items:center;gap:7px;font:inherit;font-size:12px;font-weight:600;color:var(--mut,#a0a0ab);background:transparent;border:1px solid var(--line,#34343a);padding:5px 9px;cursor:pointer}
.seasonbtn:hover{color:var(--tx,#ececf0);border-color:var(--ac,#2db868)}
.seasonbtn canvas{width:18px;height:15px;}
.seasonbtn.off{opacity:.55}.seasonbtn.off span{text-decoration:line-through}
@media (max-width:760px){.seasonbtn span{display:none}.seasonbtn{padding:5px 7px}}`;
  document.head.appendChild(style);

  // ---- rendu : profondeur, rotation, dépôt au sol, fonte ------------------------------------
  // Chaque effet a son propre dessin (flocon à 6 branches, feuille qui ondule, bloc Minecraft…).
  // Les éléments qui touchent le sol s'y posent, forment un petit tas pour la neige, puis fondent.
  // ---- rendu : une palette et des dessins par saison, dépôt au sol, fonte, feux d'artifice ----
  // Chaque saison choisit ses éléments dans KINDS ; chaque élément a son propre dessin.
  const KINDS = {
    snow: ["snow"], halloween: ["bats", "bats", "ghosts", "bats"], mcbirthday: ["xp", "xp", "pixblocks", "xp", "pixblocks"],
    sun: ["mote"], solvarix: ["solcube", "solcube", "solcube", "mote", "mote"], easter: ["eggs", "eggs", "butter"], thanksgiving: ["maple", "maple", "oak", "acorn"],
    hearts: ["hearts"], confetti: ["confetti"], fireworks: ["confetti"], twinkle: ["twinkle"],
  };
  const DENSITY = { snow: .45, halloween: .05, mcbirthday: .12, sun: .07, solvarix: .06, easter: .05, thanksgiving: .1, hearts: .05, confetti: .1, fireworks: .08, twinkle: .09 };
  const SETTLES = new Set(["snow", "maple", "oak", "acorn", "confetti", "pixblocks", "eggs", "solcube"]);   // ce qui se pose au sol
  const LIFE = { snow: [6000, 14000], maple: [7000, 12000], oak: [7000, 12000], acorn: [6000, 10000], confetti: [4000, 8000], pixblocks: [9000, 16000], eggs: [8000, 14000], solcube: [7000, 13000] };
  let canvas, ctx, parts = [], rest = [], pile = null, booms = [], rockets = [], raf = 0, tmo = 0, last = 0, cur = null, W = 0, H = 0, DPR = 1, rocketT = 0, timeT = 0;
  const rnd = (a, b) => a + Math.random() * (b - a);
  const pick = (a) => a[(Math.random() * a.length) | 0];
  const surfaceAt = (x) => (pile && pile[Math.max(0, Math.min(W - 1, x | 0))]) || 0;
  const PILE_MAX = () => Math.min(H * .045, 40);
  const paused = () => document.hidden || /\bsx-(eco|idle|playing)\b/.test(document.body.className) || matchMedia("(prefers-reduced-motion: reduce)").matches;

  // Textures façon Minecraft (8×8 pixels, générées une fois)
  const PIX = {};
  function pixTex(kind) {
    if (PIX[kind]) return PIX[kind];
    const pal = { creeper: ["#4ea83a", "#3d8a2d", "#6cc24a"], grass: ["#5b8731", "#4a7a2a", "#6fa03c"], dirt: ["#8b5a2b", "#7a4c22", "#9c6a35"], stone: ["#7f7f7f", "#6a6a6a", "#8f8f8f"],
      diamond: ["#5dd8d6", "#3fb8b6", "#8cf0ee"], gold: ["#f6d33b", "#e0b82a", "#fff07a"] }[kind];
    const c = document.createElement("canvas"); c.width = c.height = 8; const x = c.getContext("2d");
    for (let j = 0; j < 8; j++) for (let i = 0; i < 8; i++) { x.fillStyle = pick(pal); x.fillRect(i, j, 1, 1); }
    if (kind === "grass") { x.fillStyle = "#6fb83e"; x.fillRect(0, 0, 8, 2); }
    if (kind === "creeper") { x.fillStyle = "#0e1a0a"; x.fillRect(1, 2, 2, 2); x.fillRect(5, 2, 2, 2); x.fillRect(3, 4, 2, 1); x.fillRect(2, 5, 1, 2); x.fillRect(5, 5, 1, 2); x.fillRect(3, 6, 2, 1); }
    if (kind === "dirt" || kind === "grass") { x.fillStyle = "#5a3a1a"; for (let i = 0; i < 6; i++) x.fillRect((Math.random() * 8) | 0, 3 + ((Math.random() * 5) | 0), 1, 1); }
    return (PIX[kind] = c);
  }

  function spawn(fx, colors, anywhere) {
    const z = Math.random(), k = pick(KINDS[fx] || ["confetti"]), cs = colors.length ? colors : ["#ffffff"];
    const p = { fx, k, z, c: pick(cs), c2: pick(cs), kind: pick(["grass", "dirt", "stone", "diamond", "gold", "creeper", "creeper"]), pat: (Math.random() * 3) | 0,
      rot: rnd(0, 6.28), spin: 0, ph: rnd(0, 6.28), drift: 0, vx: 0, vy: 0, r: 2, flat: false, x: rnd(0, W), y: 0 };
    if (k === "bats" || k === "butter") { // volent horizontalement, d'un bord à l'autre
      const dir = Math.random() < .5 ? -1 : 1;
      Object.assign(p, { r: k === "bats" ? 9 + z * 6 : 9 + z * 4, vx: dir * rnd(.9, 1.7), vy: rnd(-.2, .2), y: rnd(H * .04, H * .6), x: anywhere ? rnd(0, W) : (dir > 0 ? -40 : W + 40) });
      return p;
    }
    switch (k) {
      case "snow": Object.assign(p, { r: 1.4 + z * 3.2, vy: .35 + z * 1, drift: .35 + z * .5, spin: rnd(-.015, .015) }); break;
      case "ghosts": Object.assign(p, { r: 9 + z * 6, vy: -(.2 + z * .25), drift: .6 }); break;
      case "xp": Object.assign(p, { r: 2.6 + z * 2, vy: -(.3 + z * .4), drift: .3 }); break;
      case "pixblocks": Object.assign(p, { r: 7 + z * 4, vy: 1.1 + z * .8, drift: .08, spin: rnd(-.03, .03) }); break;
      case "mote": Object.assign(p, { r: .8 + z * 1.4, vy: -(.1 + z * .25), drift: .6 }); break;
      case "eggs": Object.assign(p, { r: 11 + z * 4, vy: .8 + z * .5, drift: .4, spin: rnd(-.02, .02) }); break;
      case "maple": Object.assign(p, { r: 8 + z * 5, vy: .6 + z * .6, drift: 1.3, spin: rnd(-.03, .03) }); break;
      case "oak": Object.assign(p, { r: 8 + z * 4, vy: .55 + z * .5, drift: 1.1, spin: rnd(-.025, .025) }); break;
      case "acorn": Object.assign(p, { r: 5 + z * 2, vy: 1 + z * .4, drift: .15 }); break;
      case "hearts": Object.assign(p, { r: 4 + z * 3, vy: -(.35 + z * .5), drift: .7, spin: rnd(-.008, .008) }); break;
      case "confetti": Object.assign(p, { r: 2.5 + z * 1.8, vy: 1 + z * 1, drift: .9, spin: rnd(-.05, .05) }); break;
      case "solcube": Object.assign(p, { r: 8 + z * 6, vy: .45 + z * .5, drift: .45, spin: rnd(-.012, .012) }); break;
      case "twinkle": Object.assign(p, { r: 1.2 + z * 1.8, vy: -(.1 + z * .3), drift: .4 }); break;
    }
    p.x = anywhere ? rnd(0, W) : rnd(0, W);
    p.y = anywhere ? rnd(0, H) : (p.vy < 0 ? H + 20 : -20);
    return p;
  }

  // Dessin d'un élément (q.k = type, q.flat = posé au sol, aplati)
  function drawShape(q) {
    const { x, y, r, rot, c, c2, k } = q;
    ctx.save(); ctx.translate(x, y); ctx.rotate(rot);
    const flatY = q.flat ? .5 : Math.abs(Math.cos(q.ph)) * .6 + .4;
    switch (k) {
      case "snow":
        if (r > 2.1) { // flocon à 6 branches avec branches latérales
          ctx.strokeStyle = c; ctx.lineWidth = Math.max(.7, r * .26); ctx.lineCap = "round"; ctx.beginPath();
          for (let i = 0; i < 6; i++) {
            const a = i * Math.PI / 3, cs = Math.cos(a), sn = Math.sin(a), bx = cs * r * .55, by = sn * r * .55;
            ctx.moveTo(0, 0); ctx.lineTo(cs * r, sn * r);
            ctx.moveTo(bx, by); ctx.lineTo(bx + Math.cos(a + .75) * r * .4, by + Math.sin(a + .75) * r * .4);
            ctx.moveTo(bx, by); ctx.lineTo(bx + Math.cos(a - .75) * r * .4, by + Math.sin(a - .75) * r * .4);
          }
          ctx.stroke();
        } else {
          const g = ctx.createRadialGradient(0, 0, 0, 0, 0, r * 2.2);
          g.addColorStop(0, c); g.addColorStop(.4, c); g.addColorStop(1, "rgba(255,255,255,0)");
          ctx.fillStyle = g; ctx.beginPath(); ctx.arc(0, 0, r * 2.2, 0, 6.283); ctx.fill();
        }
        break;
      case "bats": { // silhouette, ailes qui battent
        const w = Math.sin(q.ph * 6);
        ctx.fillStyle = "#4b2a6e";
        for (const s of [-1, 1]) {
          ctx.beginPath(); ctx.moveTo(0, -r * .1);
          ctx.quadraticCurveTo(s * r * .9, -r * (.7 + .5 * w), s * r * 1.7, -r * (.1 + .4 * w));
          ctx.quadraticCurveTo(s * r * 1.1, r * .3, s * r * .7, r * .15);
          ctx.quadraticCurveTo(s * r * .35, r * .35, 0, r * .35); ctx.fill();
        }
        ctx.beginPath(); ctx.ellipse(0, 0, r * .3, r * .45, 0, 0, 6.283); ctx.fill();
        ctx.fillStyle = "#ff8a00"; ctx.fillRect(-r * .16, -r * .3, r * .1, r * .1); ctx.fillRect(r * .06, -r * .3, r * .1, r * .1);
        break; }
      case "butter": { const f = Math.abs(Math.cos(q.ph * 4)) * .8 + .2;
        for (const s of [-1, 1]) {
          ctx.save(); ctx.scale(s * f, 1); ctx.fillStyle = c;
          ctx.beginPath(); ctx.ellipse(r * .55, -r * .35, r * .65, r * .5, .4, 0, 6.283); ctx.fill();
          ctx.fillStyle = c2; ctx.beginPath(); ctx.ellipse(r * .45, r * .35, r * .4, r * .32, -.3, 0, 6.283); ctx.fill();
          ctx.restore();
        }
        ctx.fillStyle = "#3a2a2a"; ctx.fillRect(-r * .05, -r * .4, r * .1, r * .8);
        break; }
      case "ghosts": { ctx.globalAlpha *= .55; ctx.fillStyle = "#f2f0ff";
        ctx.beginPath(); ctx.arc(0, 0, r, Math.PI, 0); ctx.lineTo(r, r * 1.3);
        for (let i = 0; i < 4; i++) ctx.quadraticCurveTo(r - (i + .5) * r / 2, r * (i % 2 ? 1.3 : .8), r - (i + 1) * r / 2, r * 1.3);
        ctx.closePath(); ctx.fill();
        ctx.fillStyle = "#1b1024"; ctx.beginPath(); ctx.ellipse(-r * .38, -r * .1, r * .16, r * .22, 0, 0, 6.283); ctx.ellipse(r * .38, -r * .1, r * .16, r * .22, 0, 0, 6.283); ctx.fill();
        break; }
      case "xp": { const pulse = .6 + .4 * Math.sin(q.ph * 3);
        const g = ctx.createRadialGradient(0, 0, 0, 0, 0, r * 3.2); g.addColorStop(0, "#f2ffc4"); g.addColorStop(.3, "#7cfc4a"); g.addColorStop(1, "rgba(124,252,74,0)");
        ctx.globalAlpha *= pulse; ctx.fillStyle = g; ctx.beginPath(); ctx.arc(0, 0, r * 3.2, 0, 6.283); ctx.fill(); break; }
      case "pixblocks": { ctx.imageSmoothingEnabled = false;
        ctx.fillStyle = "rgba(0,0,0,.35)"; ctx.fillRect(-r - 1, -r + 1.5, r * 2 + 2, r * 2 + 2);
        ctx.drawImage(pixTex(q.kind), -r, -r, r * 2, r * 2); break; }
      case "mote": { const g = ctx.createRadialGradient(0, 0, 0, 0, 0, r * 3); g.addColorStop(0, "#fffbe6"); g.addColorStop(.3, c); g.addColorStop(1, "rgba(255,176,32,0)");
        ctx.fillStyle = g; ctx.beginPath(); ctx.arc(0, 0, r * 3, 0, 6.283); ctx.fill(); break; }
      case "eggs": { ctx.scale(1, q.flat ? .75 : 1);
        ctx.fillStyle = c; ctx.beginPath(); ctx.ellipse(0, 0, r * .78, r, 0, 0, 6.283); ctx.fill();
        ctx.save(); ctx.clip(); ctx.strokeStyle = c2; ctx.fillStyle = c2; ctx.lineWidth = r * .22; ctx.beginPath();
        if (q.pat === 0) { for (let j = -1; j <= 1; j++) { ctx.moveTo(-r, j * r * .5); ctx.lineTo(r, j * r * .5); } ctx.stroke(); }
        else if (q.pat === 1) { ctx.moveTo(-r, -r * .6); for (let i = -5; i <= 5; i++) ctx.lineTo(i * r * .2, i % 2 ? r * .25 : -r * .45); ctx.stroke(); }
        else { for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) { ctx.beginPath(); ctx.arc(i * r * .5 + (j % 2) * r * .15, j * r * .5, r * .16, 0, 6.283); ctx.fill(); } }
        ctx.restore();
        ctx.fillStyle = "rgba(255,255,255,.45)"; ctx.beginPath(); ctx.ellipse(-r * .25, -r * .45, r * .16, r * .28, 0, 0, 6.283); ctx.fill();
        break; }
      case "maple": { ctx.scale(1, flatY); ctx.fillStyle = c;
        ctx.beginPath(); for (let i = 0; i < 10; i++) { const a = -Math.PI / 2 + i * Math.PI / 5, rr = i % 2 ? r * .42 : r; ctx.lineTo(Math.cos(a) * rr, Math.sin(a) * rr); } ctx.closePath(); ctx.fill();
        ctx.strokeStyle = "rgba(60,20,0,.4)"; ctx.lineWidth = .7; ctx.beginPath(); ctx.moveTo(0, r * .9); ctx.lineTo(0, -r * .7); ctx.stroke(); break; }
      case "oak": { ctx.scale(1, flatY); ctx.fillStyle = c;
        for (let i = 0; i < 5; i++) { const a = i * 1.256 - 1.57; ctx.beginPath(); ctx.arc(Math.cos(a) * r * .55, Math.sin(a) * r * .55, r * .42, 0, 6.283); ctx.fill(); }
        ctx.beginPath(); ctx.arc(0, 0, r * .7, 0, 6.283); ctx.fill(); break; }
      case "acorn": { ctx.fillStyle = "#8a5a2a"; ctx.beginPath(); ctx.ellipse(0, r * .25, r * .6, r * .8, 0, 0, 6.283); ctx.fill();
        ctx.fillStyle = "#4b2e12"; ctx.beginPath(); ctx.ellipse(0, -r * .35, r * .75, r * .45, 0, 0, 6.283); ctx.fill(); break; }
      case "hearts": { const s = r / 5; ctx.scale(s, s); ctx.fillStyle = c; ctx.beginPath();
        ctx.moveTo(0, 1.5); ctx.bezierCurveTo(-5, -2, -2.5, -5.5, 0, -2.5); ctx.bezierCurveTo(2.5, -5.5, 5, -2, 0, 1.5); ctx.fill(); break; }
      case "confetti": ctx.scale(1, Math.abs(Math.cos(q.ph)) * .8 + .2); ctx.fillStyle = c; ctx.fillRect(-r, -r * .5, r * 2, r); break;
      case "mound": { ctx.scale(q.sc ?? 1, q.sc ?? 1); const w = r * 4.5, g = ctx.createLinearGradient(0, -r * .6, 0, r * .3); g.addColorStop(0, "#ffffff"); g.addColorStop(1, "#b9cfe6"); ctx.fillStyle = g; ctx.beginPath(); ctx.ellipse(0, 0, w, r * 1.7, 0, Math.PI, 0); ctx.closePath(); ctx.fill(); break; }
      case "solcube": { // cube façon logo Solvarix : trois faces vertes et lignes entrelacées
        const s = r, a = s * .866, h = s * .5;
        ctx.scale(1, q.flat ? .55 : 1);
        ctx.fillStyle = "#7cc242"; ctx.beginPath(); ctx.moveTo(0, -s); ctx.lineTo(a, -h); ctx.lineTo(0, 0); ctx.lineTo(-a, -h); ctx.closePath(); ctx.fill();
        ctx.fillStyle = "#4f9a22"; ctx.beginPath(); ctx.moveTo(-a, -h); ctx.lineTo(0, 0); ctx.lineTo(0, s); ctx.lineTo(-a, h); ctx.closePath(); ctx.fill();
        ctx.fillStyle = "#2f6315"; ctx.beginPath(); ctx.moveTo(0, 0); ctx.lineTo(a, -h); ctx.lineTo(a, h); ctx.lineTo(0, s); ctx.closePath(); ctx.fill();
        ctx.strokeStyle = "#0d1a08"; ctx.lineWidth = Math.max(.6, s * .09); ctx.beginPath();
        ctx.moveTo(-a * .55, -h * .6); ctx.lineTo(0, -s * .35); ctx.lineTo(a * .55, -h * .6);
        ctx.moveTo(-a * .5, h * .25); ctx.lineTo(-a * .5, h * .9); ctx.moveTo(a * .5, h * .25); ctx.lineTo(a * .5, h * .9);
        ctx.stroke();
        ctx.strokeStyle = "rgba(182,242,107,.7)"; ctx.lineWidth = Math.max(.5, s * .05); ctx.beginPath();
        ctx.moveTo(0, -s); ctx.lineTo(a, -h); ctx.lineTo(a, h); ctx.stroke(); break; }
      case "twinkle": { ctx.fillStyle = c;
        ctx.beginPath(); ctx.moveTo(0, -r * 2.2); ctx.lineTo(r * .35, 0); ctx.lineTo(0, r * 2.2); ctx.lineTo(-r * .35, 0); ctx.closePath(); ctx.fill();
        ctx.beginPath(); ctx.moveTo(-r * 2.2, 0); ctx.lineTo(0, r * .35); ctx.lineTo(r * 2.2, 0); ctx.lineTo(0, -r * .35); ctx.closePath(); ctx.fill(); break; }
    }
    ctx.restore();
  }

  // Tas de neige : profil lissé en 3 passes (les bosses se fondent), tracé en courbes,
  // dégradé blanc → bleu, liseré clair sur le sommet
  function drawPile() {
    if (!pile) return;
    let src = pile;
    for (let pass = 0; pass < 3; pass++) {
      const out = new Float32Array(W + 1);
      for (let x = 0; x <= W; x++) { let s = 0, n = 0; for (let k = -8; k <= 8; k++) { const j = x + k; if (j >= 0 && j <= W) { s += src[j]; n++; } } out[x] = s / n; }
      src = out;
    }
    const pts = []; let maxH = 0;
    for (let x = 0; x <= W; x += 4) { const h = src[Math.min(W, x)]; maxH = Math.max(maxH, h); pts.push([x, H - h]); }
    const topPath = () => {
      ctx.moveTo(pts[0][0], pts[0][1]);
      for (let i = 1; i < pts.length - 1; i++) { const mx = (pts[i][0] + pts[i + 1][0]) / 2, my = (pts[i][1] + pts[i + 1][1]) / 2; ctx.quadraticCurveTo(pts[i][0], pts[i][1], mx, my); }
      ctx.lineTo(pts[pts.length - 1][0], pts[pts.length - 1][1]);
    };
    if (maxH < .5) return;
    ctx.beginPath(); ctx.moveTo(0, H); ctx.lineTo(pts[0][0], pts[0][1]); topPath(); ctx.lineTo(W, H); ctx.closePath();
    const g = ctx.createLinearGradient(0, H - maxH, 0, H);
    g.addColorStop(0, "#ffffff"); g.addColorStop(.45, "#e6f0fa"); g.addColorStop(1, "#a9c3dd");
    ctx.fillStyle = g; ctx.fill();
    ctx.beginPath(); topPath(); ctx.strokeStyle = "rgba(255,255,255,.85)"; ctx.lineWidth = 1.1; ctx.stroke();
  }

  // Au sol : chaque flocon ajoute une bosse douce au tas ; les autres éléments restent posés
  function land(p) {
    const i = Math.max(0, Math.min(W - 1, p.x | 0));
    if (p.k === "snow") {
      const s = 16, amp = p.r * .75, cap = Math.min(H * .09, 70);
      for (let k = -Math.ceil(s * 2.5); k <= Math.ceil(s * 2.5); k++) { const j = i + k; if (j >= 0 && j < W) pile[j] = Math.min(cap, pile[j] + amp * Math.exp(-(k * k) / (2 * s * s))); }
      return;
    }
    if (pile) { const add = p.r * .15;
      for (let k = -5; k <= 5; k++) { const j = i + k; if (j >= 0 && j < W) pile[j] = Math.min(PILE_MAX(), pile[j] + add * (1 - Math.abs(k) / 6)); } }
    const L = LIFE[p.k] || [6000, 9000];
    rest.push({ ...p, y: H - surfaceAt(p.x) - p.r * .3, rot: p.k === "maple" || p.k === "oak" ? rnd(-.4, .4) : p.rot, flat: true, t: 0, life: rnd(L[0], L[1]) });
    if (rest.length > 320) rest.splice(0, rest.length - 320);
  }

  // Neige posée sur les lignes de texte / éléments : même rendu que le tas du bas (congère lisse),
  // un profil par ligne. Elle fond par le dessus (la base reste sur la ligne), sans trous.
  let elemPiles = [];
  function addElementSnow(p, r) {
    const oy = Math.round(r.top - r.bt);
    let e = elemPiles.find((q) => q.el === r.el && q.oy === oy);
    if (!e) {
      const w = Math.max(10, Math.ceil(r.right - r.left));
      e = { el: r.el, oy, ox0: r.left - r.bl, w, arr: new Float32Array(w + 1) };
      elemPiles.push(e);
    }
    const c = Math.max(0, Math.min(e.w, Math.round(p.x - r.left))), s = 9, amp = p.r * 1.4, cap = Math.min(30, H * .06);
    for (let k = -Math.ceil(s * 2.5); k <= Math.ceil(s * 2.5); k++) { const j = c + k; if (j >= 0 && j <= e.w) e.arr[j] = Math.min(cap, e.arr[j] + amp * Math.exp(-(k * k) / (2 * s * s))); }
  }
  // Dessine une congère à partir d'un profil : base fixe, hauteur lissée, liseré clair
  function drawDrift(arr, x0, base, w) {
    let src = arr;
    for (let pass = 0; pass < 3; pass++) {
      const out = new Float32Array(w + 1);
      for (let x = 0; x <= w; x++) { let s = 0, n = 0; for (let k = -4; k <= 4; k++) { const j = x + k; if (j >= 0 && j <= w) { s += src[j]; n++; } } out[x] = s / n; }
      src = out;
    }
    let maxH = 0; const pts = [];
    for (let x = 0; x <= w; x += 2) { const h = src[Math.min(w, x)]; maxH = Math.max(maxH, h); pts.push([x0 + x, base - h]); }
    if (maxH < 2.5) return;
    const top = () => {
      ctx.moveTo(pts[0][0], pts[0][1]);
      for (let i = 1; i < pts.length - 1; i++) { const mx = (pts[i][0] + pts[i + 1][0]) / 2, my = (pts[i][1] + pts[i + 1][1]) / 2; ctx.quadraticCurveTo(pts[i][0], pts[i][1], mx, my); }
      ctx.lineTo(pts[pts.length - 1][0], pts[pts.length - 1][1]);
    };
    ctx.beginPath(); ctx.moveTo(pts[0][0], base); ctx.lineTo(pts[0][0], pts[0][1]); top(); ctx.lineTo(pts[pts.length - 1][0], base); ctx.closePath();
    const g = ctx.createLinearGradient(0, base - maxH, 0, base);
    g.addColorStop(0, "#ffffff"); g.addColorStop(.5, "#e6f0fa"); g.addColorStop(1, "#a9c3dd");
    ctx.fillStyle = g; ctx.fill();
    if (maxH > 3) { ctx.beginPath(); top(); ctx.strokeStyle = "rgba(255,255,255,.8)"; ctx.lineWidth = 1; ctx.stroke(); }
  }
  // Fonte (uniforme sur toute la hauteur) puis dessin de chaque congère posée
  function meltAndDrawElemPiles(f, snowing) {
    const d = snowing ? Math.pow(.998, f) : Math.pow(.9, f / 60);
    elemPiles = elemPiles.filter((e) => {
      for (let i = 0; i <= e.w; i++) e.arr[i] *= d;
      let m = 0; for (let i = 0; i <= e.w; i++) if (e.arr[i] > m) m = e.arr[i];
      if (m < 2.5) return false;
      const b = e.el.getBoundingClientRect(); const base = b.top + e.oy;
      if (b.width > 0 && base > 60 && base < H + 40) drawDrift(e.arr, b.left + e.ox0, base, e.w);
      return true;
    });
  }

  // ---- calques : derrière le contenu / devant le contenu, et réaction aux éléments de la page ----
  // Calque arrière (derrière les sections et boutons opaques), calque avant (devant tout).
  // z < .62 : derrière ; z ≥ .62 : devant. Un flocon ou une feuille qui touche le haut d'un élément
  // (section, bouton, carte, image…) s'y pose et y reste un moment.
  let back = null, bctx = null, fctx = null, mouse = null;
  addEventListener("pointermove", (e) => { mouse = [e.clientX, e.clientY]; }, { passive: true });
  document.addEventListener("mouseleave", () => { mouse = null; });

  function ensureLayers() {
    if (back) return;
    if (APP) { back = canvas; return; } // interface opaque : un calque arrière serait invisible
    back = document.createElement("canvas"); back.id = "seasonBack";
    back.style.cssText = "position:fixed;inset:0;width:100vw;height:100vh;z-index:1;pointer-events:none";
    canvas.before(back);
    if (!document.getElementById("seasonLayers")) {
      const st = document.createElement("style"); st.id = "seasonLayers";
      st.textContent = "#seasonFx{z-index:60 !important}section,footer,main{position:relative}header,nav,main,section,footer{z-index:2}";
      document.head.appendChild(st);
    }
  }
  function setLayer(front) { ctx = front ? fctx : bctx; }

  function resize() {
    if (!canvas) return;
    ensureLayers();
    fctx = canvas.getContext("2d"); bctx = back.getContext("2d");
    W = innerWidth; H = innerHeight; DPR = Math.min(2, devicePixelRatio || 1);
    for (const c of [canvas, back]) { c.width = Math.ceil(W * DPR); c.height = Math.ceil(H * DPR); }
    fctx.setTransform(DPR, 0, 0, DPR, 0, 0); bctx.setTransform(DPR, 0, 0, DPR, 0, 0);
    ctx = fctx;
    pile = new Float32Array(W + 1); rest = []; booms = []; rockets = [];
    const n = Math.round((W * H / 1000) * (DENSITY[cur.fx] || .08));
    parts = Array.from({ length: Math.max(14, Math.min(220, n)) }, () => spawn(cur.fx, cur.colors, true));
  }

  // Ciel du soleil (anniversaire Solvarix) : halo ambré, rayons qui tournent lentement
  function drawSun() {
    const sx = W * .92, sy = H * .05, R = Math.max(W, H);
    const g = ctx.createRadialGradient(sx, sy, 0, sx, sy, R * .6);
    g.addColorStop(0, "rgba(255,200,80,.28)"); g.addColorStop(.35, "rgba(255,160,30,.1)"); g.addColorStop(1, "rgba(255,140,0,0)");
    ctx.globalAlpha = 1; ctx.fillStyle = g; ctx.fillRect(0, 0, W, H);
    ctx.save(); ctx.translate(sx, sy); ctx.rotate(timeT * .00006); ctx.fillStyle = "rgba(255,210,100,.06)";
    for (let i = 0; i < 16; i++) { ctx.rotate(Math.PI * 2 / 16); ctx.beginPath(); ctx.moveTo(0, 0); ctx.lineTo(-46, R * 1.2); ctx.lineTo(46, R * 1.2); ctx.closePath(); ctx.fill(); }
    ctx.restore();
    const d = ctx.createRadialGradient(sx, sy, 0, sx, sy, 50); d.addColorStop(0, "#fffbe6"); d.addColorStop(.35, "#ffd76a"); d.addColorStop(1, "rgba(255,176,32,0)");
    ctx.fillStyle = d; ctx.beginPath(); ctx.arc(sx, sy, 50, 0, 6.283); ctx.fill();
  }

  // Fond Solvarix : halo vert en haut à gauche + treillis isométrique discret qui défile
  function drawSolBg() {
    const g = ctx.createRadialGradient(W * .08, H * .02, 0, W * .08, H * .02, Math.max(W, H) * .55);
    g.addColorStop(0, "rgba(95,168,42,.22)"); g.addColorStop(.4, "rgba(95,168,42,.07)"); g.addColorStop(1, "rgba(95,168,42,0)");
    ctx.globalAlpha = 1; ctx.fillStyle = g; ctx.fillRect(0, 0, W, H);
    const step = 58, sl = H * .577, shift = (timeT * .012) % step;
    ctx.strokeStyle = "rgba(124,194,66,.13)"; ctx.lineWidth = 1; ctx.beginPath();
    for (let x = -sl + shift; x < W; x += step) { ctx.moveTo(x, 0); ctx.lineTo(x + sl, H); }
    for (let x = -shift; x < W + sl; x += step) { ctx.moveTo(x, 0); ctx.lineTo(x - sl, H); }
    ctx.stroke();
  }

  // Feux d'artifice : fusées qui montent puis explosent en gerbes qui retombent
  function updateFireworks(dt, f) {
    rocketT -= dt;
    if (rocketT <= 0) { rocketT = rnd(900, 1800); rockets.push({ x: rnd(W * .12, W * .88), y: H + 10, vy: -rnd(9, 12), tgt: rnd(H * .12, H * .42), c: pick(cur.colors), c2: pick(cur.colors), tr: [] }); }
    rockets = rockets.filter((r) => {
      r.tr.push([r.x, r.y]); if (r.tr.length > 12) r.tr.shift();
      r.y += r.vy * f; r.vy *= .99;
      if (r.y <= r.tgt || r.vy > -2) { burst(r.x, r.y, r.c, r.c2); return false; }
      ctx.globalAlpha = .85; ctx.strokeStyle = r.c; ctx.lineWidth = 1.5; ctx.beginPath();
      r.tr.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
      ctx.lineTo(r.x, r.y); ctx.stroke();
      ctx.fillStyle = "#ffffff"; ctx.beginPath(); ctx.arc(r.x, r.y, 1.8, 0, 6.283); ctx.fill();
      return true;
    });
    booms = booms.filter((b) => {
      b.t += dt; if (b.t > b.life) return false;
      const a = Math.max(0, 1 - b.t / b.life);
      for (const s of b.s) {
        const d = Math.pow(.985, f);
        s.vy += (b.kind === "willow" ? .05 : .03) * f; s.vx *= d; s.vy *= d;
        s.x += s.vx * f; s.y += s.vy * f;
        s.tr.push([s.x, s.y]); if (s.tr.length > (b.kind === "willow" ? 14 : 7)) s.tr.shift();
        if (b.t > s.delay) { // traînée qui scintille
          ctx.globalAlpha = a * (.55 + .45 * Math.sin((b.t + s.ph * 100) * .04));
          ctx.strokeStyle = s.c; ctx.lineWidth = 1.6; ctx.beginPath();
          s.tr.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
          ctx.stroke();
          ctx.fillStyle = s.c; ctx.fillRect(s.x, s.y, 2, 2);
        }
      }
      return true;
    });
  }
  // Gerbe : pivoine (ronde), anneau, palmier (double couche) ou saule (traînées qui retombent)
  function burst(x, y, c, c2) {
    const kind = pick(["peony", "ring", "palm", "willow"]);
    const n = kind === "ring" ? 44 : 64, s = [];
    for (let i = 0; i < n; i++) {
      const a = i / n * 6.283 + rnd(-.03, .03);
      let v = kind === "ring" ? 3.2 : rnd(1.6, 3.8);
      if (kind === "palm") v = (i % 2 ? 2.2 : 3.8) * rnd(.92, 1.08);
      s.push({ x, y, vx: Math.cos(a) * v, vy: Math.sin(a) * v, c: Math.random() < .6 ? c : c2, tr: [], delay: rnd(0, 120), ph: rnd(0, 6) });
    }
    booms.push({ s, t: 0, life: kind === "willow" ? 2800 : 1800, kind });
  }

  // Surfaces où les décorations peuvent se poser : les LIGNES de texte réelles (pas la boîte de la section),
  // les boutons, les images et les cartes. Jamais l'en-tête, le menu ni le pied de page.
  let rectCache = [], rectAt = -1e9;
  const TARGETS = APP ? "button, .btn, img, figure, .card, .panel" : "h1, h2, h3, p, li, button, .btn, img, figure, .card";
  const TEXT_TAGS = new Set(["H1", "H2", "H3", "P", "LI", "BUTTON"]);
  function rectsNow(now) {
    if (now - rectAt < 120) return rectCache; // mis à jour environ 8 fois par seconde
    rectAt = now; const out = [];
    document.querySelectorAll(TARGETS).forEach((el) => {
      if (el.closest(APP ? "header, nav, footer, aside, .side, #accPanel, #seasonCount" : "header, nav, footer")) return;
      const cs = getComputedStyle(el); if (cs.visibility === "hidden" || cs.display === "none" || +cs.opacity === 0) return;
      const eb = el.getBoundingClientRect();
      if (eb.width < 40 || eb.bottom < 80 || eb.top > H - 40) return;
      let list;
      if (TEXT_TAGS.has(el.tagName) || el.classList.contains("btn")) { const rg = document.createRange(); rg.selectNodeContents(el); list = [...rg.getClientRects()]; }
      else list = [eb];
      for (const r of list) {
        if (r.width < 20 || r.height < 4 || r.top < 80 || r.top > H - 30) continue;
        out.push({ el, top: r.top, left: r.left, right: r.right, bl: eb.left, bt: eb.top });
      }
    });
    rectCache = out; return out;
  }
  function elementLanding(p, rects) {
    for (const r of rects) if (p.x > r.left + 4 && p.x < r.right - 4 && p.py <= r.top && p.y >= r.top - p.r * .6) return r;
    return null;
  }
  // Posé sur une ligne de texte : suit l'élément quand on défile
  function landOn(p, r) {
    const same = rest.filter((q) => q.el === r.el);
    if (same.length > 26) rest.splice(rest.indexOf(same[0]), 1);
    const L = LIFE[p.k] || [6000, 9000];
    rest.push({ ...p, k: p.k === "snow" ? "mound" : p.k, rot: 0, el: r.el, ox: p.x - r.bl, oy: r.top - r.bt, flat: true, t: 0, life: rnd(L[0], L[1]) });
  }

  function frame(ts) {
    raf = 0;
    if (!canvas) return;
    if (paused()) { fctx.clearRect(0, 0, W, H); bctx.clearRect(0, 0, W, H); tmo = setTimeout(() => { tmo = 0; raf = requestAnimationFrame(frame); }, 700); return; }
    const dt = Math.min(50, last ? ts - last : 16.7); last = ts; const f = dt / 16.67; timeT += dt;
    fctx.clearRect(0, 0, W, H); bctx.clearRect(0, 0, W, H);
    const rects = rectsNow(ts);
    // Cycle de la neige : 60 s qui tombe (le tas grossit), puis 60 s sans neige (le tas fond et rétrécit)
    const snowing = (timeT % 120000) < 60000;
    const fresh = () => (snowing || cur.fx !== "snow") ? spawn(cur.fx, cur.colors, false) : { ...spawn(cur.fx, cur.colors, false), y: -1e6 };

    setLayer(false);
    if (cur.fx === "snow") meltAndDrawElemPiles(f, snowing); if (cur.fx === "sun") drawSun(); if (cur.fx === "solvarix") drawSolBg();
    if (pile) { if (cur.fx === "snow") { const d = snowing ? Math.pow(.998, f) : Math.pow(.9, f / 60); for (let i = 0; i <= W; i++) pile[i] *= d; drawPile(); } else { const m = .05 * f; for (let i = 0; i <= W; i++) if (pile[i] > 0) pile[i] = Math.max(0, pile[i] - m); } }

    rest = rest.filter((q) => (q.t += dt) < q.life);
    for (const q of rest) {
      const a = q.t < q.life * .6 ? 1 : Math.max(0, 1 - (q.t - q.life * .6) / (q.life * .4));
      let x = q.x, y = q.y;
      if (q.el) { const b = q.el.getBoundingClientRect(); x = b.left + q.ox; y = b.top + q.oy - q.r * .3; if (y < 80 || y > H + 40) continue; }
      setLayer(q.z >= .62); ctx.globalAlpha = a * .95; drawShape({ ...q, x, y, sc: q.k === "mound" ? Math.max(.12, 1 - q.t / q.life) : 1 });
    }

    if (cur.fx === "fireworks") { setLayer(true); ctx.globalCompositeOperation = "lighter"; updateFireworks(dt, f); ctx.globalCompositeOperation = "source-over"; }

    for (let i = 0; i < parts.length; i++) {
      const p = parts[i];
      p.ph += .025 * f; p.rot += (p.spin || 0) * f;
      if (mouse) {
        const dx = p.x - mouse[0], dy = p.y - mouse[1], d2 = dx * dx + dy * dy;
        if (d2 < 9000) { const d = Math.sqrt(d2) || 1, push = (1 - d / 95) * 1.6; p.x += dx / d * push * f; p.y += dy / d * push * f; }
      }
      p.py = p.y;
      p.x += (Math.sin(p.ph) * p.drift * .55 + p.vx + (p.k === "snow" ? Math.sin(timeT * .0004) * .35 : 0)) * f;
      p.y += p.vy * f;
      if (SETTLES.has(p.k) && (p.vy > 0 || p.y > H - 30)) {
        const hit = elementLanding(p, rects);
        if (hit) { if (cur.fx === "snow") { if (snowing) addElementSnow(p, hit); } else landOn(p, hit); parts[i] = fresh(); continue; }
        if (p.y >= H - surfaceAt(p.x) - p.r * .2) { if (snowing || cur.fx !== "snow") land(p); parts[i] = fresh(); continue; }
      }
      if (p.y < -40 || p.y > H + 40 || p.x < -60 || p.x > W + 60) { parts[i] = fresh(); continue; }
      setLayer(p.z >= .62);
      ctx.globalAlpha = p.k === "snow" ? .5 + .5 * p.z : p.k === "twinkle" ? .5 + .5 * Math.sin(p.ph * 2) : .95;
      drawShape(p);
    }
    ctx.globalAlpha = 1;
    raf = requestAnimationFrame(frame);
  }

  // Compte à rebours (Nouvel An) : affiché dans le coin haut
  const CD_WORD = { fr: "Nouvel An dans", en: "New Year in", es: "Año Nuevo en", de: "Neujahr in", pt: "Ano Novo em" };
  let cd = null;
  function nextDate(md) {
    const now = NOW(); let d = new Date(now.getFullYear(), +md.slice(0, 2) - 1, +md.slice(3, 5));
    if (d <= now) d = new Date(now.getFullYear() + 1, +md.slice(0, 2) - 1, +md.slice(3, 5));
    return d;
  }
  function hideCountdown() { if (cd) { clearInterval(cd.id); cd.el.remove(); cd = null; } }
  function showCountdown(s) {
    hideCountdown();
    if (!s || !s.countdown) return;
    if (!document.getElementById("seasonCountStyle")) {
      const st = document.createElement("style"); st.id = "seasonCountStyle";
      st.textContent = "#seasonCount{position:fixed;right:16px;bottom:14px;z-index:5;pointer-events:none;background:rgba(12,12,12,.6);backdrop-filter:blur(6px);border-left:3px solid #ffb020;padding:7px 11px 8px;color:#cfc8b4;font:500 11px/1.3 system-ui,sans-serif;letter-spacing:.02em;text-align:left;opacity:.92}#seasonCount b{display:block;color:#ffd76a;font:600 13px ui-monospace,Consolas,monospace;margin-top:3px}";
      document.head.appendChild(st);
    }
    const el = document.createElement("div"); el.id = "seasonCount"; el.setAttribute("data-no-i18n", "");
    document.body.appendChild(el);
    const target = nextDate(s.countdown), word = CD_WORD[lang()] || CD_WORD.fr;
    const tick = () => {
      const ms = target - NOW();
      if (ms <= 0) { el.innerHTML = "<b>Bonne année !</b>"; return; }
      const d = Math.floor(ms / 864e5), h = Math.floor(ms % 864e5 / 36e5), m = Math.floor(ms % 36e5 / 6e4), sec = Math.floor(ms % 6e4 / 1e3);
      el.innerHTML = `${word}<br><b>${d} j ${String(h).padStart(2, "0")} h ${String(m).padStart(2, "0")} min ${String(sec).padStart(2, "0")} s</b>`;
    };
    tick(); cd = { el, id: setInterval(tick, 1000) };
  }

  const seasonName = (s) => s.name[lang()] || s.name.fr || s.id;
  function clearFx() {
    if (raf) cancelAnimationFrame(raf); if (tmo) clearTimeout(tmo); raf = tmo = 0;
    canvas?.remove(); back?.remove(); elemPiles = []; back = bctx = fctx = null; canvas = ctx = null; parts = []; rest = []; pile = null; last = 0; hideCountdown();
    document.querySelectorAll(".seasonSprite").forEach((e) => e.remove());
  }
  function paintButton(btn, on) {
    btn.classList.toggle("off", !on); btn.setAttribute("aria-pressed", String(on));
    btn.title = HINT[lang()] || HINT.fr;
    btn.querySelector("span").textContent = seasonName(cur);
  }
  function mountButton(on) {
    let btn = document.querySelector(".seasonbtn");
    if (!btn) {
      btn = document.createElement("button"); btn.type = "button"; btn.className = "seasonbtn";
      btn.append(spriteCanvas(cur.sprite || "star", ""), document.createElement("span"));
      btn.addEventListener("click", () => { put(PREF, get(PREF) === "off" ? "on" : "off"); refresh(); });
      const nav = document.querySelector("header nav") || document.querySelector("header .wrap");
      const sel = nav && nav.querySelector("select.lang");
      sel ? sel.before(btn) : nav?.appendChild(btn);
    } else {
      btn.firstElementChild.replaceWith(spriteCanvas(cur.sprite || "star", ""));
    }
    btn.querySelector("canvas").setAttribute("data-s", cur.id);
    paintButton(btn, on);
  }
  function refresh() { return APP ? appRefresh() : siteRefresh(); }
  function siteRefresh() {
    const now = NOW(), forced = new URLSearchParams(location.search).get("season"); // ?season=halloween pour voir une saison
    const s = (forced && calendar().find((x) => x.id === forced)) || calendar().find((x) => isActive(x, now));
    document.querySelector(".seasonbtn") && !s && document.querySelector(".seasonbtn").remove();
    if (!s) { clearFx(); cur = null; return; }
    const changed = !cur || cur.id !== s.id;
    cur = { ...s, colors: s.colors.length ? s.colors : ["#ffffff"] };
    const on = get(PREF) !== "off";
    mountButton(on);
    if (!on) return clearFx();
    if (!changed && canvas) return;
    clearFx();
    canvas = document.createElement("canvas"); canvas.id = "seasonFx"; document.body.appendChild(canvas);
    ctx = canvas.getContext("2d"); resize(); showCountdown(cur);
    const sp = cur.sprite && spriteCanvas(cur.sprite, "seasonSprite"), brand = document.querySelector("header .brand");
    if (sp && brand) brand.appendChild(sp);
    raf = requestAnimationFrame(frame);
  }

  // ---- launcher : étiquette « Saison », réglage Paramètres, pas de bouton d'en-tête ----
  const WORD = { fr: "Saison", en: "Season", es: "Temporada", de: "Saison", pt: "Temporada" };
  const label = (s) => `${WORD[lang()] || WORD.fr} · ${seasonName(s)}`;
  function appStop() {
    clearFx();
    document.querySelectorAll(".seasontag").forEach((e) => e.remove());
    document.body.removeAttribute("data-season"); cur = null;
  }
  function appStart(s) {
    if (cur && cur.id === s.id && canvas) { const t = document.querySelector(".seasontag"); if (t) t.textContent = label(s); return; }
    appStop();
    document.body.dataset.season = s.id;
    cur = { ...s, colors: s.colors.length ? s.colors : ["#ffffff"] };
    canvas = document.createElement("canvas"); canvas.id = "seasonFx"; document.body.appendChild(canvas);
    ctx = canvas.getContext("2d"); resize(); showCountdown(cur);
    const sp = cur.sprite && spriteCanvas(cur.sprite, "seasonSprite"), brand = document.querySelector(".brand");
    if (brand) {
      if (sp) brand.appendChild(sp);
      const tag = document.createElement("div"); tag.className = "seasontag"; tag.textContent = label(cur); tag.setAttribute("data-no-i18n", "");
      brand.after(tag);
    }
    raf = requestAnimationFrame(frame);
  }
  const appEnabled = () => { try { return typeof opt === "function" ? opt("seasons", true) !== false : true; } catch { return true; } };
  function appRefresh() {
    if (!appEnabled()) return appStop();
    const now = NOW(), s = calendar().find((x) => isActive(x, now));
    s ? appStart(s) : appStop();
  }

  if (APP) {
    addEventListener("resize", () => cur && canvas && resize());
    document.addEventListener("sxlang", () => { const t = document.querySelector(".seasontag"); if (t && cur) t.textContent = label(cur); });
    document.addEventListener("change", (e) => { if (e.target?.matches?.('[data-opt="seasons"]')) setTimeout(refresh, 0); });
    setInterval(refresh, 30 * 60 * 1000);
    // on attend que la configuration du launcher soit chargée pour lire l'option
    let tries = 0;
    const wait = setInterval(() => {
      if ((typeof S !== "undefined" && S.cfg) || ++tries > 40) { clearInterval(wait); refresh(); refreshRemote(); }
    }, 250);
  } else {
    addEventListener("resize", () => cur && canvas && resize());
    document.addEventListener("i18n", () => { const b = document.querySelector(".seasonbtn"); if (b && cur) paintButton(b, get(PREF) !== "off"); });
    setInterval(refresh, 30 * 60 * 1000); // le changement de jour est pris en compte sans recharger
    refresh(); refreshRemote();
  }

  window.SXSeasons = { calendar, isActive, easter, thanksgiving, refresh, preview: (id) => { const s = calendar().find((x) => x.id === id); APP && s && appStart(s); } };
})();
