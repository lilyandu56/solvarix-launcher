// Mise à jour du launcher (équivalent de solvarix_update.py) : vérifie au démarrage, propose, télécharge et installe.
(() => {
  const S = () => window.Solvarix;
  const CHECK_AFTER_MS = 3500;       // après le chargement, comme la vérification en thread de la version Python
  const RECHECK_MS = 6 * 3600 * 1000; // puis toutes les 6 h tant que le launcher reste ouvert
  let shown = false;

  function css() {
    if (document.getElementById("updCss")) return;
    const st = document.createElement("style");
    st.id = "updCss";
    st.textContent = `
#updBar{position:fixed;z-index:9000;left:50%;bottom:max(16px,env(safe-area-inset-bottom));transform:translateX(-50%);
  width:min(560px,calc(100vw - 24px));display:flex;flex-wrap:wrap;align-items:center;gap:10px 14px;padding:12px 14px;
  background:rgba(18,18,24,.96);border:1px solid var(--accent);box-shadow:0 8px 30px rgba(0,0,0,.5);color:var(--text)}
#updBar .t{flex:1 1 220px;min-width:0}
#updBar .t b{display:block}
#updBar .t small{color:var(--muted);display:block;overflow-wrap:anywhere}
#updBar .bar{flex:1 1 100%;height:6px;background:var(--panel2);display:none}
#updBar .bar i{display:block;height:100%;width:0;background:var(--accent)}
#updBar .act{display:flex;gap:8px;flex-wrap:wrap}
#updBar button{min-height:38px}
@media (max-width:480px){#updBar .act{width:100%}#updBar .act button{flex:1}}`;
    document.head.append(st);
  }

  function bar(info) {
    if (document.getElementById("updBar")) return;
    css();
    const e = S().esc;
    const box = document.createElement("div");
    box.id = "updBar"; box.setAttribute("role", "alert");
    box.innerHTML = `<div class="t"><b>Mise à jour disponible : ${e(info.version)}</b>
      <small>Version actuelle ${e(info.current)}${info.asset_name ? " · " + e(info.asset_name) : ""}</small></div>
      <div class="act"><button class="primary" data-a="go">Mettre à jour</button><button data-a="later">Plus tard</button></div>
      <div class="bar"><i></i></div>`;
    document.body.append(box);
    const prog = box.querySelector(".bar"), fill = prog.querySelector("i");
    const un = S().listen("update-progress", (ev) => { fill.style.width = ev.payload + "%"; });
    box.querySelector('[data-a="later"]').onclick = () => { box.remove(); un.then((f) => f()); };
    const go = box.querySelector('[data-a="go"]');
    go.onclick = async () => {
      go.disabled = true; go.textContent = "Téléchargement…"; prog.style.display = "block";
      try {
        await S().call("update_install");   // télécharge, lance l'installateur puis ferme le launcher
      } catch (_) {
        go.disabled = false; go.textContent = "Réessayer"; prog.style.display = "none";
      }
    };
  }

  async function check(manual = false) {
    try {
      const info = await S().call("update_check", {}, true);
      if (info.available) { if (!shown || manual) { shown = true; bar(info); } return info; }
      if (manual) S().toast("Solvarix est à jour (" + info.current + ")", "ok");
      return info;
    } catch (e) {
      if (manual) S().toast("Vérification impossible : " + e, "err");
    }
  }

  window.SolvarixUpdate = { check };
  window.addEventListener("load", () => {
    setTimeout(() => check(false), CHECK_AFTER_MS);
    setInterval(() => check(false), RECHECK_MS);
  });
})();
