/* Importer depuis Minecraft Launcher : reprend les profils du launcher officiel comme instances. */
(() => {
  const b = document.getElementById("mcImport"); if (!b) return;
  b.onclick = async () => {
    try {
      const n = await call("mc_import");
      toast(n ? `${n} instance(s) importée(s).` : "Aucun nouveau profil à importer.", n ? "ok" : "info");
      if (n) await loadState();
    } catch (e) { /* message déjà affiché par call() */ }
  };
})();
