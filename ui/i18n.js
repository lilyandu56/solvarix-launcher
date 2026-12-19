// Langue du launcher : détection automatique selon le PC au premier lancement, puis choix libre dans Paramètres.
// Le HTML et le JS restent écrits en français ; chaque texte exact est remplacé par sa traduction (i18n-data.js).
// Ce qui n'a pas de traduction reste en français.
(() => {
  "use strict";
  const LANGS = { fr: "Français", en: "English", es: "Español", de: "Deutsch", pt: "Português" };
  const LOCALES = { fr: "fr-FR", en: "en-GB", es: "es-ES", de: "de-DE", pt: "pt-PT" };
  const KEY = "sx_lang";
  const DATA = window.SX_I18N_DATA || {};
  const store = {
    get: () => { try { return localStorage.getItem(KEY); } catch { return null; } },
    set: (v) => { try { localStorage.setItem(KEY, v); } catch { /* stockage indisponible */ } },
  };

  // langue du système : français, anglais, espagnol, allemand, portugais ; sinon anglais
  function detect() {
    const list = (navigator.languages && navigator.languages.length ? navigator.languages : [navigator.language || "fr"]);
    for (const l of list) { const c = String(l).slice(0, 2).toLowerCase(); if (LANGS[c]) return c; }
    return "en";
  }

  // mode : "auto" (suit la langue du PC) ou un code de langue choisi dans Paramètres
  let mode = store.get();
  if (mode !== "auto" && !LANGS[mode]) { mode = "auto"; store.set(mode); }
  const effective = () => (mode === "auto" ? detect() : mode);
  let lang = effective();

  const norm = (s) => s.replace(/\s+/g, " ").trim();
  const SKIP = new Set(["SCRIPT", "STYLE", "TEXTAREA", "CANVAS"]);
  const ATTRS = ["placeholder", "title", "aria-label"];
  const texts = new WeakMap(); // nœud texte -> { src, out }
  const attrs = new WeakMap(); // élément -> { attribut: { src, out } }

  function translate(src) {
    if (lang === "fr") return src;
    const tr = (DATA[lang] || {})[norm(src)];
    if (!tr) return src;
    return src.match(/^\s*/)[0] + tr + src.match(/\s*$/)[0];
  }

  function doText(node) {
    const cur = node.nodeValue;
    if (!cur || !cur.trim()) return;
    const p = node.parentNode;
    if (p && (SKIP.has(p.nodeName) || p.closest?.("[data-no-i18n]"))) return;
    let rec = texts.get(node);
    if (!rec || cur !== rec.out) rec = { src: cur, out: cur }; // texte réécrit par le launcher : nouvelle source
    const out = translate(rec.src);
    rec.out = out; texts.set(node, rec);
    if (out !== cur) node.nodeValue = out;
  }

  function doAttrs(el) {
    if (!el.getAttribute || el.closest?.("[data-no-i18n]")) return;
    let m = attrs.get(el);
    for (const a of ATTRS) {
      const cur = el.getAttribute(a);
      if (!cur) continue;
      if (!m) { m = {}; attrs.set(el, m); }
      let rec = m[a];
      if (!rec || cur !== rec.out) rec = { src: cur, out: cur };
      const out = translate(rec.src);
      rec.out = out; m[a] = rec;
      if (out !== cur) el.setAttribute(a, out);
    }
  }

  function walk(root) {
    if (root.nodeType === 3) return doText(root);
    if (root.nodeType !== 1 || SKIP.has(root.nodeName)) return;
    doAttrs(root);
    const tw = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT);
    for (let n = tw.nextNode(); n; n = tw.nextNode()) {
      if (n.nodeType === 3) doText(n);
      else if (!SKIP.has(n.nodeName)) doAttrs(n);
    }
  }

  const observer = new MutationObserver((muts) => {
    for (const m of muts) {
      if (m.type === "childList") m.addedNodes.forEach(walk);
      else if (m.type === "characterData") doText(m.target);
      else if (m.type === "attributes") doAttrs(m.target);
    }
  });

  function apply() {
    document.documentElement.lang = lang;
    walk(document.body);
    document.dispatchEvent(new CustomEvent("sxlang", { detail: lang }));
  }

  function set(m) { // m : "auto" ou un code de langue
    if (m !== "auto" && !LANGS[m]) return;
    mode = m; store.set(m);
    const l = effective();
    if (l === lang) return;
    lang = l;
    apply();
  }

  window.SXI18N = {
    langs: LANGS,
    lang: () => lang,
    mode: () => mode,
    locale: () => LOCALES[lang] || "fr-FR",
    set,
    t: (fr) => translate(fr),
  };

  // le sélecteur de Paramètres (id setLang) et la config du launcher pilotent la langue
  document.addEventListener("change", (e) => { if (e.target?.id === "setLang") set(e.target.value); });
  let tries = 0;
  const wait = setInterval(() => {
    if (typeof S !== "undefined" && S.cfg) { clearInterval(wait); const c = S.cfg.lang; if (c && c !== mode) set(c); }
    else if (++tries > 40) clearInterval(wait);
  }, 250);

  apply();
  observer.observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ATTRS });
})();
