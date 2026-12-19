// Page « Bedrock » : lance Minecraft Bedrock (Windows) installé depuis le Microsoft Store, rejoint un serveur, ouvre les dossiers, importe du contenu.
(() => {
  const { registerPage, call, toast } = window.Solvarix;
  let info = null;

  const edHtml = (id, title) => `<div class="panel bdEd" data-ed="${id}">
    <h3>${title}</h3>
    <p class="small muted bdSt">Détection…</p>
    <div class="btns">
      <button class="primary bdPlay" disabled>Jouer</button>
      <button class="bdStore" hidden>Obtenir sur le Microsoft Store</button>
    </div></div>`;

  function paint(sec) {
    sec.querySelector("#bdNo").hidden = info.supported;
    sec.querySelector("#bdMain").hidden = !info.supported;
    if (!info.supported) return;
    for (const id of ["release", "preview"]) {
      const ed = info[id], box = sec.querySelector(`.bdEd[data-ed="${id}"]`);
      box.querySelector(".bdSt").textContent = ed.installed
        ? `Installé, version ${ed.version}. ${ed.data_dir ? `${ed.worlds} monde(s).` : "Lance le jeu une première fois pour créer ses dossiers."}`
        : "Non installé.";
      box.querySelector(".bdPlay").disabled = !ed.installed;
      box.querySelector(".bdStore").hidden = ed.installed;
    }
    sec.querySelector("#bdJoin").disabled = !info.release.installed;
    sec.querySelector("#bdServer").disabled = !info.release.installed;
  }

  async function refresh(sec) {
    sec.querySelectorAll(".bdSt").forEach((p) => (p.textContent = "Détection…"));
    try { info = await call("bedrock_info", {}, true); }
    catch (e) { info = { supported: true, release: {}, preview: {} }; toast(String(e), "err"); }
    paint(sec);
  }

  registerPage({
    id: "bedrock", label: "Bedrock", icon: "B",
    html: `<header><div><h2>Minecraft Bedrock</h2></div></header>
      <p class="muted">Lance le vrai Minecraft Bedrock de Windows 10/11 depuis le launcher. Le jeu doit être installé depuis le Microsoft Store ou l'application Xbox (licence requise). Le launcher ne le télécharge pas et ne le modifie pas.</p>
      <p class="small muted" id="bdNo" hidden>Bedrock n'est disponible que sous Windows. Sous Linux, un launcher communautaire existe (mcpelauncher).</p>
      <div id="bdMain">
        ${edHtml("release", "Bedrock Edition")}
        ${edHtml("preview", "Bedrock Preview")}
        <div class="panel">
          <h3>Rejoindre un serveur</h3>
          <p class="small muted">Lance Bedrock et se connecte directement (Bedrock Edition, pas Preview). Le port par défaut est 19132.</p>
          <div class="tools"><input id="bdServer" placeholder="play.exemple.net:19132" spellcheck="false" autocomplete="off"><button id="bdJoin" disabled>Rejoindre</button></div>
        </div>
        <div class="panel">
          <h3>Contenu</h3>
          <div class="tools">
            <button data-sub="minecraftWorlds">Mondes</button>
            <button data-sub="resource_packs">Packs de ressources</button>
            <button data-sub="behavior_packs">Packs de comportement</button>
            <button data-sub="skin_packs">Packs de skins</button>
            <button id="bdImport">Importer (.mcworld, .mcpack, .mcaddon, .mctemplate)</button>
            <button id="bdRefresh">Actualiser</button>
          </div>
        </div>
      </div>`,
    onShow: (sec) => refresh(sec),
    init: (sec) => {
      const run = (fn) => async () => { try { await fn(); } catch (_) { /* erreur déjà affichée par call() */ } };
      sec.querySelectorAll(".bdEd").forEach((box) => {
        box.querySelector(".bdPlay").onclick = run(async () => {
          await call("bedrock_play", { edition: box.dataset.ed, server: null });
          toast("Bedrock se lance…", "ok");
        });
        box.querySelector(".bdStore").onclick = run(() => call("bedrock_store", { edition: box.dataset.ed }));
      });
      const join = run(async () => {
        const server = sec.querySelector("#bdServer").value.trim();
        if (!server) return toast("Entre l'adresse du serveur.", "err");
        await call("bedrock_play", { edition: "release", server });
        toast("Connexion au serveur…", "ok");
      });
      sec.querySelector("#bdJoin").onclick = join;
      sec.querySelector("#bdServer").onkeydown = (e) => { if (e.key === "Enter") join(); };
      sec.querySelectorAll("[data-sub]").forEach((b) => (b.onclick = run(() => call("bedrock_open", { edition: "release", sub: b.dataset.sub }))));
      sec.querySelector("#bdImport").onclick = run(async () => {
        const n = await call("bedrock_import", {});
        if (n) toast(`${n} fichier(s) envoyé(s) à Bedrock.`, "ok");
      });
      sec.querySelector("#bdRefresh").onclick = run(() => refresh(sec));
    },
  });
})();
