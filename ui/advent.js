/* Calendriers de la Boutique Solvarix : calendrier de l'Avent + deux semaines d'anniversaire (Minecraft, SolvarixLauncher).
   - Chaque calendrier revient chaque année, uniquement pendant sa période, avec ses propres cases :
       Avent : 24 cases du 1er au 30 décembre (disparaît le 31) · Anniversaire de Minecraft : 7 cases du 14 au 20 mai · Anniversaire de SolvarixLauncher : 7 cases du 31 octobre au 6 novembre (dépôt créé le 3 novembre 2026).
   - La case du jour s'ouvre gratuitement. Une case ratée se rachète avec des Rix, et son contenu reste une SURPRISE : on ne le découvre qu'après l'ouverture.
   - Le contenu est tiré du catalogue de la boutique : un article ajouté plus tard à la boutique (thème, cape, fonction SolvarixSync...) entre tout seul dans le calendrier, sur une case à venir non ouverte.
   - Avent complet : 7 jours en mode développeur (tout gratuit), puis ce qui a été acheté pendant ce temps disparaît. Semaine d'anniversaire complète : un gros bonus de Rix.
   S'appuie sur window.Shop (shop.js) et window.Rix (rix.js). État : localStorage « sx.advent » (Avent) et « sx.ev.<id> » (anniversaires), par année. */
(() => {
  "use strict";
  if (!window.Shop || !window.Rix || !window.Solvarix) return;
  const { toast, esc } = window.Solvarix;
  const SH = () => window.Shop;
  const BASE = { common: 60, rare: 100, epic: 180, legendary: 300 };                    // valeur d'un article sans prix (cadeaux exclusifs)
  const NEVER = new Set(["cape_import", "music_mod", "skin_menu", "mod_controllable"]);  // les gros déblocages restent à acheter
  const worth = (id) => { const it = SH().item(id); if (!it) return 0; if (it.type === "boost") return 80; return it.price || BASE[it.rarity] || 60; };
  const isPrio = (id) => { const it = SH().item(id); return !!it && (it.x || it.type === "tool"); };       // exclusifs et fonctions SolvarixSync : toujours dans le calendrier
  const rngOf = (seed) => { let a = seed >>> 0; return () => { a = (a + 0x6D2B79F5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; };
  const shuf = (arr, seed) => { const r = rngOf(seed), a = arr.slice(); for (let i = a.length - 1; i > 0; i--) { const j = Math.floor(r() * (i + 1)); [a[i], a[j]] = [a[j], a[i]]; } return a; };
  const day0 = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate());

  /* ───────────── Les calendriers ───────────── */
  // fixed : cases au contenu fixé (rix / items) ; itemDays : cases « article » piochées dans le catalogue ; la dernière case est le grand cadeau.
  const CALS = [
    {
      id: "advent", ev: "advent", season: "noel", key: "sx.advent", tab: "Calendrier", icon: "🎁", doors: 24, banner: "advent_banner.jpg", door: "advent_door.png",
      title: () => "Calendrier de l'Avent",
      start: (y) => new Date(y, 11, 1), end: (y) => new Date(y, 11, 30), trial: true,
      fixed: { 1: { rix: 30 }, 2: { rix: 40 }, 4: { rix: 50 }, 5: { items: ["boost24"] }, 8: { rix: 60 }, 10: { rix: 50 }, 13: { items: ["boost24"] }, 14: { rix: 60 }, 16: { rix: 80 }, 18: { rix: 90 }, 19: { items: ["boost24"] }, 20: { rix: 80 }, 22: { rix: 100 }, 23: { rix: 120 }, 24: { rix: 150, items: ["theme_noel"] } },
      itemDays: [3, 6, 7, 9, 11, 12, 15, 17, 21],
      intro: "Une case par jour, jusqu'au 24. Chaque case est une surprise : tu ne sais ce qu'elle cache qu'après l'avoir ouverte. Une case ratée se rachète avec des Rix. Le calendrier revient chaque 1er décembre et disparaît le 31.",
      endText: (n) => `Tout ouvrir = <b>7 jours en mode développeur</b>`,
    },
    {
      id: "mcbday", ev: "mcbday", season: "mcbday", key: "sx.ev.mcbday", tab: "Anniv. Minecraft", icon: "🎂", doors: 7, banner: "banners/event_mcbday.jpg", door: "event_door.png",
      title: (y) => `Anniversaire de Minecraft · ${y - 2009} ans`,
      start: (y) => new Date(y, 4, 14), end: (y) => new Date(y, 4, 20),
      fixed: { 1: { rix: 25 }, 3: { rix: 35 }, 4: { rix: 60, items: ["theme_mcbday"] }, 5: { items: ["boost24"] }, 7: { rix: 100, items: ["fx_confetti"] } },
      itemDays: [2, 6],
      intro: "Minecraft fête son anniversaire le 17 mai ! Sept cases du 14 au 20 mai, toutes des surprises, avec un thème exclusif le jour J et des confettis dans tes menus. Une case ratée se rachète avec des Rix.",
      endText: () => `Tout ouvrir = <b>150 Rix de bonus</b>`, bonus: 150,
    },
    {
      id: "sxbday", ev: "sxbday", season: "sxbday", key: "sx.ev.sxbday", tab: "Anniv. Solvarix", icon: "🎉", doors: 7, banner: "banners/event_sxbday.jpg", door: "event_door.png",
      title: (y) => (y - 2026 > 0 ? `Anniversaire de SolvarixLauncher · ${y - 2026} an${y - 2026 > 1 ? "s" : ""}` : "Naissance de SolvarixLauncher"),
      start: (y) => new Date(y, 9, 31), end: (y) => new Date(y, 10, 6),
      fixed: { 1: { rix: 25 }, 3: { rix: 35 }, 4: { rix: 60, items: ["theme_sxbday"] }, 5: { items: ["boost24"] }, 7: { rix: 100, items: ["fx_confetti"] } },
      itemDays: [2, 6],
      intro: "SolvarixLauncher est né le 3 novembre 2026 ! Sept cases du 31 octobre au 6 novembre, toutes des surprises, avec un thème exclusif le jour J et des confettis dans tes menus. Une case ratée se rachète avec des Rix.",
      endText: () => `Tout ouvrir = <b>150 Rix de bonus</b>`, bonus: 150,
    },
  ];

  /* ───────────── Dates ───────────── */
  const now = () => new Date();
  const dev = () => window.Rix.realDev() && !window.Rix.asPlayer();
  const yearOf = () => now().getFullYear();
  const idxOf = (c) => Math.floor((day0(now()) - day0(c.start(yearOf()))) / 864e5) + 1;                 // numéro de la case du jour (1 = premier jour)
  const inWindow = (c) => { const i = idxOf(c); return i >= 1 && day0(now()) <= day0(c.end(yearOf())); };
  const visible = (c) => inWindow(c) || window.Rix.realDev();                                            // le compte développeur peut tout tester toute l'année
  const todayOf = (c) => (inWindow(c) ? idxOf(c) : (window.Rix.realDev() ? c.doors : 0));
  const toMidnight = () => { const d = now(); d.setHours(24, 0, 0, 0); return d.getTime() - Date.now(); };
  const hhmm = (ms) => { const m = Math.max(0, Math.floor(ms / 60000)); return `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")}`; };
  const dayhh = (ms) => { const h = Math.max(0, Math.ceil(ms / 3600000)); return h >= 24 ? `${Math.floor(h / 24)} j ${h % 24} h` : `${h} h`; };

  /* ───────────── Plan et état ───────────── */
  const fixedItems = (c) => Object.values(c.fixed).flatMap((r) => r.items || []);
  // Articles du catalogue qui peuvent tomber dans ce calendrier : tout nouvel article y entre tout seul.
  const poolIds = (c) => SH().ids().filter((id) => {
    const it = SH().item(id);
    if (!it || !["theme", "cape", "tool"].includes(it.type) || SH().permanent.includes(id) || NEVER.has(id) || fixedItems(c).includes(id)) return false;
    if (it.x && it.ev !== c.ev) return false;                                                            // exclusif d'un autre calendrier
    if (it.type === "tool") { const l = window.Rix.seasonsOf(id); if (l.length && !l.includes(c.season)) return false; }   // effet d'une autre saison
    return true;
  });
  function newPlan(c, y) {
    const pool = poolIds(c), prio = pool.filter(isPrio), rest = shuf(pool.filter((id) => !isPrio(id)), y * 31 + c.doors);
    const picks = prio.concat(rest).slice(0, c.itemDays.length).sort((a, b) => worth(a) - worth(b));       // les meilleurs articles vers la fin
    const days = JSON.parse(JSON.stringify(c.fixed));
    c.itemDays.forEach((d, i) => { days[d] = picks[i] ? { items: [picks[i]] } : { rix: 40 }; });
    return { days, known: pool, added: [] };
  }
  const stores = {};
  function load(c) {
    if (stores[c.id]) return stores[c.id];
    let st = { year: yearOf(), opened: {}, plan: null, doneYear: 0 };
    try { const s = JSON.parse(localStorage.getItem(c.key)); if (s && s.year === yearOf()) st = { year: s.year, opened: s.opened || {}, plan: s.plan || null, doneYear: s.doneYear || s.trialYear || 0 }; } catch { /* repart de zéro */ }
    return (stores[c.id] = st);
  }
  const save = (c) => { try { localStorage.setItem(c.key, JSON.stringify(load(c))); } catch {} };
  const isOpen = (c, d) => !!load(c).opened[d];
  const openedCount = (c) => Object.keys(load(c).opened).length;
  // Le plan est créé à la première visite de l'année, puis complété quand de nouveaux articles arrivent dans la boutique.
  function planNow(c) {
    const st = load(c);
    if (!st.plan) { st.plan = newPlan(c, yearOf()); save(c); }
    const t = todayOf(c), fresh = poolIds(c).filter((id) => !st.plan.known.includes(id));
    if (fresh.length) {
      st.plan.added = st.plan.added || [];
      for (const id of fresh) {
        st.plan.known.push(id);
        const future = (d) => d > t && d < c.doors && !isOpen(c, d);
        const ordinary = (x) => { const cur = (st.plan.days[x].items || [])[0]; return !isPrio(cur) && !st.plan.added.includes(cur); };
        let d = c.itemDays.find((x) => future(x) && st.plan.days[x] && ordinary(x));                         // remplace un article « ordinaire » à venir
        if (d == null) d = Object.keys(c.fixed).map(Number).find((x) => future(x) && !(c.fixed[x].items || []).length);   // sinon transforme une case Rix à venir
        if (d != null) { st.plan.days[d] = { rix: Math.round((st.plan.days[d].rix || 0) / 2), items: [id] }; st.plan.added.push(id); }
      }
      save(c);
    }
    return st.plan;
  }
  const reward = (c, d) => planNow(c).days[d] || { rix: 30 };
  const value = (c, d) => { const r = reward(c, d); return (r.rix || 0) + (r.items || []).reduce((n, id) => n + worth(id), 0); };
  const catchPrice = (c, d) => Math.max(20, Math.round((value(c, d) * 0.6) / 5) * 5);                     // arrondi : le prix ne trahit pas le contenu
  const nameOf = (id) => SH().item(id)?.name || id;
  const label = (c, d) => { const r = reward(c, d); return [r.rix ? `${r.rix} Rix` : "", ...(r.items || []).map(nameOf)].filter(Boolean).join(" + "); };   // n'est montré qu'APRÈS l'ouverture

  /* ───────────── Ouverture d'une case ───────────── */
  const coin = '<img src="rix.png" alt="" class="sh-coin">';
  const icon = (id) => { const it = SH().item(id); return it ? SH().art(it) : '<div class="sh-glyph">★</div>'; };

  function modal(html) {
    return new Promise((resolve) => {
      document.querySelector(".pmov")?.remove();
      const ov = document.createElement("div"); ov.className = "pmov";
      ov.innerHTML = `<div class="pmbox glass" style="width:min(460px,100%)">${html}</div>`;
      document.body.append(ov);
      const done = (v) => { ov.remove(); resolve(v); };
      ov.querySelector('[data-a="ok"]')?.addEventListener("click", () => done(true));
      ov.querySelector('[data-a="no"]')?.addEventListener("click", () => done(false));
      ov.addEventListener("click", (e) => { if (e.target === ov) done(false); });
    });
  }

  let busy = false;
  async function openDoor(c, day) {
    if (busy || isOpen(c, day) || day < 1 || day > c.doors) return;
    const t = todayOf(c), st = load(c);
    if (day > t && !dev()) return toast("Cette case n'est pas encore ouverte.");
    busy = true;
    try {
      const price = catchPrice(c, day), late = day < t;
      if (late) {
        if (!window.Rix.canPay(price)) return toast(`Il te manque ${price - window.Rix.balance()} Rix pour rattraper la case ${day}.`);
        const ok = await modal(`<h3>Rattraper la case ${day} ?</h3>
          <p class="muted small">Tu as raté ce jour-là : pour l'ouvrir maintenant, il faut payer.</p>
          <p>Récompense : <b>surprise !</b> Tu la découvriras en l'ouvrant.</p>
          <p>${coin} <b>${window.Rix.isDev() ? "Gratuit (dev)" : price + " Rix"}</b></p>
          <div class="btns end" style="margin-top:12px"><button data-a="no">Annuler</button><button class="primary" data-a="ok">Rattraper</button></div>`);
        if (!ok) return;
        if (!window.Rix.pay(price, `${c.tab} : rattrapage de la case ${day}`)) return toast("Achat impossible : solde insuffisant.", "err");
      }
      st.opened[day] = Date.now(); save(c);
      // Récompenses. Un objet déjà possédé est remplacé par des Rix.
      const r = reward(c, day), got = []; let rix = r.rix || 0;
      for (const id of r.items || []) {
        const it = SH().item(id); if (!it) continue;
        if (await SH().grantItem(id)) got.push({ id, text: it.name, tag: "Nouveau !" });
        else { const b = Math.round(worth(id) * 0.5); rix += b; got.push({ id, text: it.name, tag: `Déjà à toi : +${b} Rix à la place` }); }
      }
      if (rix) window.Rix.grant(rix, `${c.tab} : case ${day}`);
      SH().refresh();
      const lines = [...(r.rix ? [{ rixIcon: true, text: `${r.rix} Rix`, tag: "" }] : []), ...got];
      await modal(`<h3>Case ${day} ouverte !</h3>
        <div class="ad-got">${lines.map((l) => `<div class="ad-gotrow"><div class="sh-art ad-gotart">${l.rixIcon ? '<img src="rix.png" alt="" style="width:44px;height:44px;object-fit:contain;image-rendering:pixelated">' : icon(l.id)}</div><div><b>${esc(l.text)}</b><div class="muted small">${esc(l.tag)}</div></div></div>`).join("")}</div>
        ${late ? "" : '<p class="muted small">Reviens demain pour la case suivante.</p>'}
        <div class="btns end" style="margin-top:12px"><button class="primary" data-a="ok">Super !</button></div>`);
      await maybeFinish(c);
    } finally { busy = false; SH().refresh(); }
  }

  // Toutes les cases ouvertes : Avent = une semaine de mode développeur ; anniversaire = gros bonus de Rix (une seule fois par année).
  async function maybeFinish(c) {
    const st = load(c);
    if (openedCount(c) < c.doors || st.doneYear === yearOf()) return;
    st.doneYear = yearOf(); save(c);
    if (c.trial) {
      if (dev()) return toast("Calendrier complet ! (Ton compte développeur a déjà tout gratuit.)", "ok");
      window.Rix.trial.start(7);
      await modal(`<h3>Calendrier complet !</h3>
        <p>Bravo, tu as ouvert les 24 cases. Ta récompense : <b>7 jours en mode développeur</b>.</p>
        <p class="muted small">Pendant une semaine, tout est gratuit dans la Boutique et les fonctions SolvarixSync sont débloquées. À la fin, tout ce que tu auras acheté pendant ce temps disparaîtra de ton inventaire. Ce que tu avais avant reste à toi.</p>
        <div class="btns end" style="margin-top:12px"><button class="primary" data-a="ok">C'est parti !</button></div>`);
    } else {
      window.Rix.grant(c.bonus, `${c.tab} : semaine complète`);
      await modal(`<h3>Semaine complète !</h3>
        <p>Bravo, tu as ouvert les ${c.doors} cases. Bonus de fête : ${coin} <b>${c.bonus} Rix</b>.</p>
        <div class="btns end" style="margin-top:12px"><button class="primary" data-a="ok">Merci !</button></div>`);
    }
  }

  function resetAll(c) { stores[c.id] = { year: yearOf(), opened: {}, plan: null, doneYear: 0 }; save(c); SH().refresh(); toast(`${c.tab} réinitialisé (dev).`, "ok"); }

  /* ───────────── Interface ───────────── */
  function door(c, day) {
    const t = todayOf(c), open = isOpen(c, day), isToday = day === t, late = day < t && !open;
    if (open) {
      const r = reward(c, day), first = (r.items || [])[0];
      return `<div class="ad-door open"><b class="ad-n">${day}</b><div class="ad-in">${first ? `<div class="ad-ico">${icon(first)}</div>` : `<img src="rix.png" alt="" class="ad-coin">`}<span class="ad-lab">${esc(label(c, day))}</span></div></div>`;
    }
    const cls = isToday ? "today" : late ? "late" : "future";
    const act = isToday ? "Ouvrir" : late ? `${coin} ${window.Rix.isDev() ? "Gratuit" : catchPrice(c, day)}` : `Dans ${day - t} j`;
    const can = isToday || late || dev();
    return `<button class="ad-door ${cls}" style="background-image:url(${c.door})" data-act="ad-open" data-cal="${c.id}" data-day="${day}"${can ? "" : " disabled"}><b class="ad-n">${day}</b><span class="ad-act">${act}</span></button>`;
  }

  function view(c) {
    planNow(c);
    const t = todayOf(c), n = openedCount(c), left = c.doors - n;
    const todayLine = t >= 1 && t <= c.doors
      ? (isOpen(c, t) ? `Case du jour ouverte. La prochaine arrive dans <b>${hhmm(toMidnight())}</b>.` : `La case n°<b>${t}</b> t'attend !`)
      : t > c.doors ? "C'est la fin de la fête. Il te reste peut-être des cases à rattraper." : "";
    const miss = Array.from({ length: Math.min(t, c.doors) }, (_, i) => i + 1).filter((d) => !isOpen(c, d) && d < t).length;
    const trial = c.trial && window.Rix.trial.active()
      ? `<div class="ad-trial">⚡ Mode développeur : encore <b>${dayhh(window.Rix.trial.left())}</b>. Tout est gratuit, mais ce que tu achètes maintenant disparaîtra à la fin.</div>` : "";
    return `<div class="ad-hero" style="background-image:url(${c.banner})"><div class="ad-title"><h2>${esc(c.title(yearOf()))}</h2>
        <p>${todayLine}</p>
        <div class="ad-prog" title="${n} / ${c.doors} cases ouvertes"><i style="width:${Math.round((n / c.doors) * 100)}%"></i><span>${n} / ${c.doors}</span></div>
        <p class="small ad-sub">${miss ? `<b>${miss}</b> case${miss > 1 ? "s" : ""} à rattraper avec des Rix · ` : ""}${c.endText()}</p></div></div>
      ${trial}
      <div class="ad-grid">${Array.from({ length: c.doors }, (_, i) => door(c, i + 1)).join("")}</div>
      <p class="muted small ad-foot">${left === 0 ? "Calendrier complet, bravo ! Rendez-vous l'année prochaine." : esc(c.intro)}</p>
      ${window.Rix.realDev() ? `<p class="muted small" style="margin-top:8px">Compte développeur : <button data-act="ad-reset" data-cal="${c.id}">Réinitialiser</button></p>` : ""}`;
  }

  for (const c of CALS) {
    SH().addTab({
      id: c.id,
      get label() { const t = todayOf(c); return c.icon + " " + c.tab + (t >= 1 && t <= c.doors && !isOpen(c, t) ? " ●" : ""); },
      visible: () => visible(c),
      view: () => view(c),
      onAct(a, ds) {
        if (ds.cal !== c.id) return false;
        if (a === "ad-open") { openDoor(c, Number(ds.day)); return true; }
        if (a === "ad-reset") { resetAll(c); return true; }
        return false;
      },
    });
  }
  setInterval(() => { if (document.querySelector(".ad-hero")) SH().refresh(); }, 60000);        // le décompte reste à jour

  const css = document.createElement("style");
  css.textContent = `
  .ad-hero{position:relative;min-height:168px;border:3px solid #000;background-size:cover;background-position:right center;box-shadow:inset 0 0 0 2px rgba(255,216,102,.35),inset 3px 3px 0 rgba(255,255,255,.14),inset -3px -3px 0 rgba(0,0,0,.5),0 6px 18px rgba(0,0,0,.45)}
  .ad-title{position:absolute;inset:0;display:flex;flex-direction:column;justify-content:center;gap:6px;padding:14px 22px;max-width:64%;background:linear-gradient(90deg,rgba(6,10,8,.92),rgba(6,10,8,.7) 72%,transparent)}
  .ad-title h2{margin:0;color:#ffd866;font-size:26px;text-shadow:3px 3px 0 #000}.ad-title p{margin:0}.ad-sub{color:#d8d8dc}
  .ad-prog{position:relative;height:18px;max-width:340px;background:#0c0f0d;border:2px solid #000;box-shadow:inset 0 0 0 1px rgba(255,255,255,.14)}
  .ad-prog i{position:absolute;left:0;top:0;bottom:0;background:repeating-linear-gradient(90deg,#d8302f 0 8px,#1f9d55 8px 16px)}
  .ad-prog span{position:absolute;inset:0;display:flex;align-items:center;justify-content:center;font-size:12px;color:#fff;text-shadow:1px 1px 0 #000}
  .ad-trial{margin:10px 0 0;padding:8px 12px;background:rgba(255,216,102,.12);border:2px solid #ffd866;color:#ffe9a3}
  .ad-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(112px,1fr));gap:12px;margin-top:14px}
  .ad-door{position:relative;aspect-ratio:1/1.04;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:3px;padding:0;font:inherit;color:#fff;cursor:pointer;border:0;border-radius:0;
    background:center/100% 100% no-repeat;filter:drop-shadow(0 4px 0 rgba(0,0,0,.45));transition:transform .12s,filter .12s}
  .ad-door:not(:disabled):hover{transform:translateY(-3px) scale(1.03)}
  .ad-n{font-size:34px;line-height:1;color:#ffe9a3;text-shadow:3px 3px 0 #000,-1px -1px 0 #000,1px -1px 0 #000,-1px 1px 0 #000;margin-top:6px}
  .ad-act{display:flex;align-items:center;gap:4px;padding:2px 9px;font-size:12px;background:rgba(0,0,0,.72);border:2px solid #000;text-shadow:none}
  .ad-door.today{animation:adGlow 1.5s ease-in-out infinite}.ad-door.today .ad-act{background:linear-gradient(90deg,#ffd866,#ffb020);color:#2b1a00;animation:adPulse 1.5s ease-in-out infinite}
  @keyframes adGlow{0%,100%{filter:drop-shadow(0 0 4px rgba(255,216,102,.55)) drop-shadow(0 4px 0 rgba(0,0,0,.45))}50%{filter:drop-shadow(0 0 16px rgba(255,216,102,1)) drop-shadow(0 4px 0 rgba(0,0,0,.45))}}
  @keyframes adPulse{0%,100%{transform:scale(1)}50%{transform:scale(1.08)}}
  .ad-door.late{filter:saturate(.5) brightness(.72) drop-shadow(0 4px 0 rgba(0,0,0,.45))}.ad-door.late .ad-act{background:rgba(120,20,20,.85);border-color:#000;color:#ffd0cb}
  .ad-door.future{filter:grayscale(.85) brightness(.5) drop-shadow(0 4px 0 rgba(0,0,0,.45));cursor:default}.ad-door:disabled{cursor:default}
  .ad-door.open{cursor:default;background:linear-gradient(180deg,#26282b,#141517);border:3px solid #000;box-shadow:inset 0 0 0 2px var(--accent),inset 3px 3px 0 rgba(255,255,255,.1),inset -3px -3px 0 rgba(0,0,0,.5),0 0 14px color-mix(in srgb,var(--accent) 40%,transparent);filter:none}
  .ad-door.open .ad-n{position:absolute;top:3px;left:7px;font-size:15px;margin:0;color:var(--accent);text-shadow:1px 1px 0 #000}
  .ad-in{display:flex;flex-direction:column;align-items:center;gap:4px;margin-top:12px;width:100%;padding:0 4px}
  .ad-ico{width:54px;height:44px;display:flex;align-items:center;justify-content:center;overflow:hidden}.ad-ico .sh-glyph{font-size:34px}.ad-ico .sh-theme{transform:scale(.55);transform-origin:center}.ad-ico .sh-cape{height:44px}.ad-ico .sh-icon{width:46px;height:46px}
  .ad-ico>*{max-width:100%;max-height:100%}
  .ad-coin{width:38px;height:38px;object-fit:contain;image-rendering:pixelated;margin-top:8px}
  .ad-lab{font-size:11px;line-height:1.15;text-align:center;color:#d8d8dc;text-shadow:none}
  .ad-got{display:flex;flex-direction:column;gap:8px;margin:10px 0}.ad-gotrow{display:flex;align-items:center;gap:12px}
  .ad-gotart{width:84px;height:68px;flex:none;display:flex;align-items:center;justify-content:center;overflow:hidden;padding:0}.ad-gotart .sh-icon{width:60px;height:60px}
  .ad-foot{margin-top:14px}
  @media(max-width:760px){.ad-title{max-width:100%}}`;
  document.head.append(css);
})();