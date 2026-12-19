/* Docteur automatique : après un plantage, analyse la partie et propose le diagnostic en un clic. */
(() => {
  listen("game-exit", async ({ payload: code }) => {
    if (code === 0 || code === -1 || code == null) return;
    const name = S.cfg && (S.cfg.last || (S.cfg.instances[0] || {}).name);
    if (!name) return;
    try {
      const d = await call("doctor_run", { name, console: $("#log")?.innerText || "", code }, true);
      if (!d || d.empty || !d.findings.length) return;
      toast(`Docteur : ${d.findings[0].title} — clique pour voir la solution.`, "err", 15000);
      const t = $("#toasts").lastElementChild;
      if (t) { t.style.cursor = "pointer"; t.onclick = () => { t.remove(); goto("doctor"); document.getElementById("doctorRun")?.click(); }; }
    } catch (e) { /* analyse best-effort */ }
  });
})();