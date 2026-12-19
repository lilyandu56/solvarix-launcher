/* Paramètres › Contrôle à distance (MCP) : activation, jeton, et tutoriel complet affiché une fois le MCP actif. */
(() => {
  "use strict";
  const inv = (c, a) => window.__TAURI__.core.invoke(c, a || {});
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
  let info = null, panel = null, showTok = false, msg = "", polls = 0;

  const copyText = async (t, btn) => {
    try { await navigator.clipboard.writeText(t); }
    catch (e) { const ta = document.createElement("textarea"); ta.value = t; document.body.appendChild(ta); ta.select(); document.execCommand("copy"); ta.remove(); }
    if (btn) { const o = btn.textContent; btn.textContent = "Copié"; setTimeout(() => { btn.textContent = o; }, 1400); }
  };
  const code = (id, text) => `<div class="mcp-code"><pre id="${id}">${esc(text)}</pre><button type="button" data-copy="${id}">Copier</button></div>`;

  const tutorial = (i) => {
    const url = i.local_url, tok = i.token;
    const base = i.lan_url ? i.lan_url.replace(/\/mcp$/, "") : "";
    const pair = base ? `${base}/?token=${tok}` : "";
    const net = i.tunnel_url ? `${i.tunnel_url}/?token=${tok}` : "";
    const claudeCode = `claude mcp add --transport http solvarix ${url} --header "Authorization: Bearer ${tok}"`;
    const claudeDesktop = JSON.stringify({ mcpServers: { solvarix: { command: "npx", args: ["-y", "mcp-remote", url, "--header", "Authorization:${SOLVARIX_AUTH}"], env: { SOLVARIX_AUTH: `Bearer ${tok}` } } } }, null, 2);
    const cursor = JSON.stringify({ mcpServers: { solvarix: { url, headers: { Authorization: `Bearer ${tok}` } } } }, null, 2);
    const vscode = JSON.stringify({ servers: { solvarix: { type: "http", url, headers: { Authorization: `Bearer ${tok}` } } } }, null, 2);
    const test = `curl ${url} -H "Authorization: Bearer ${tok}" -H "Content-Type: application/json" -d "{\\"jsonrpc\\":\\"2.0\\",\\"id\\":1,\\"method\\":\\"tools/list\\"}"`;
    return `
      <div class="mcp-tuto">
        <h4>Le MCP est actif : comment l'utiliser</h4>
        <p class="muted">Solvarix attend maintenant les demandes d'une IA ou de l'application mobile. Garde le launcher ouvert sur le PC : rien ne fonctionne s'il est fermé.</p>

        <details open><summary>1. Ton adresse et ton jeton</summary>
          <p>Le <b>jeton</b> est le mot de passe qui autorise un programme à piloter ton launcher. Ne le partage pas.</p>
          <label>Adresse MCP (sur ce PC)</label>${code("mcpUrl", url)}
          <label>Jeton</label>
          <div class="mcp-code"><pre id="mcpTok">${showTok ? esc(tok) : "•".repeat(24)}</pre>
            <button type="button" id="mcpShow">${showTok ? "Masquer" : "Afficher"}</button><button type="button" data-copytext="${esc(tok)}">Copier</button></div>
          <div class="btns"><button type="button" id="mcpRegen">Générer un nouveau jeton</button></div>
          <p class="muted small">Si tu génères un nouveau jeton, tout ce qui était connecté (IA, téléphone) doit être reconfiguré.</p>
        </details>

        <details open><summary>2. Utiliser avec une IA (Claude, Cursor, VS Code)</summary>
          <p><b>Claude Code</b> (dans un terminal) : colle cette commande, puis relance Claude Code.</p>${code("mcpCC", claudeCode)}
          <p><b>Claude Desktop</b> : ouvre Paramètres › Développeur › Modifier la configuration, colle ceci dans <code>claude_desktop_config.json</code> (il faut avoir <a href="#" data-url="https://nodejs.org">Node.js</a> installé), puis redémarre Claude Desktop.</p>${code("mcpCD", claudeDesktop)}
          <p><b>Cursor</b> : fichier <code>.cursor/mcp.json</code> (ou Paramètres › MCP › Ajouter) :</p>${code("mcpCu", cursor)}
          <p><b>VS Code</b> : fichier <code>.vscode/mcp.json</code> :</p>${code("mcpVs", vscode)}
        </details>

        <details open><summary>3. Ce que tu peux demander</summary>
          <p>Une fois connectée, écris simplement à l'IA, par exemple :</p>
          <ul>
            <li>« Quelles instances Minecraft j'ai ? »</li>
            <li>« Lance l'instance <i>Survie</i>. » puis « Où en est le lancement ? »</li>
            <li>« Crée une instance Fabric en 1.21.4 avec 6 Go de RAM. »</li>
            <li>« Cherche Sodium et installe-le sur <i>Survie</i>. »</li>
            <li>« Liste mes mondes et sauvegarde-les. »</li>
            <li>« Ferme le jeu. »</li>
          </ul>
          <p class="muted small">L'IA dispose d'outils pour les actions courantes, et de deux outils (<code>list_commands</code> et <code>invoke_command</code>) pour utiliser toutes les autres fonctions du launcher. Les actions qui suppriment quelque chose demandent une confirmation. Certaines actions ont besoin que la fenêtre Solvarix soit ouverte.</p>
        </details>

        <details open><summary>4. Utiliser avec l'application Android</summary>
          <ol>
            <li>Sur ton téléphone, ouvre <a href="#" data-url="https://solvarixlauncher.netlify.app/apk">solvarixlauncher.netlify.app/apk</a> et installe l'application Solvarix (autorise l'installation depuis ce site si Android le demande).</li>
            <li><b>Chez toi (même Wi-Fi)</b> : ${i.lan ? "l'accès réseau local est activé, c'est bon." : "coche « Autoriser les appareils du réseau local » plus haut."} Au premier lancement, Windows demande une autorisation : choisis <b>Réseaux privés</b> puis <b>Autoriser</b>.</li>
            <li><b>Partout, sans Wi-Fi (4G/5G)</b> : coche « Accès depuis Internet ». Un lien en https://….trycloudflare.com apparaît ci-dessous ; il change à chaque ouverture, donc recopie le nouveau lien dans l'application si besoin.</li>
            <li>Dans l'application, colle le lien de connexion (ou saisis l'adresse et le jeton).</li>
          </ol>
          ${net ? `<label>Lien de connexion Internet (marche partout)</label>${code("mcpPairNet", net)}` : ""}
          ${base ? `<label>Lien de connexion Wi-Fi (même réseau)</label>${code("mcpPair", pair)}` : `<p class="muted">Active « Autoriser les appareils du réseau local » pour obtenir le lien Wi-Fi.</p>`}
          <p class="muted small">Le PC doit rester allumé avec Solvarix ouvert. Autre solution sans tunnel : <a href="#" data-url="https://tailscale.com/download">Tailscale</a> sur le PC et le téléphone, puis l'adresse 100.x.x.x du PC.</p>
        </details>

        <details open><summary>5. Jouer à Minecraft depuis le téléphone</summary>
          <ol>
            <li>Coche « Partager l'écran de Minecraft » et « Autoriser les commandes tactiles » plus haut.</li>
            <li>Lance Minecraft sur le PC (par le launcher). ${i.game_window ? "Une fenêtre Minecraft est détectée." : "Aucune fenêtre Minecraft n'est ouverte pour l'instant."}</li>
            <li>Dans l'application, ouvre l'onglet <b>Écran</b> : seule la fenêtre de Minecraft est partagée, jamais le reste du PC.</li>
            <li>Joystick à gauche pour avancer, glisse à droite pour regarder, boutons pour sauter, attaquer, utiliser, ouvrir l'inventaire… Le bouton « Curseur » sert à cliquer dans les menus.</li>
          </ol>
          <p class="muted small">Sans commandes tactiles, l'écran reste en lecture seule. Il n'y a pas de son. L'image s'adapte toute seule à la vitesse de ton réseau.</p>
        </details>

        <details><summary>6. Vérifier que tout marche / dépannage</summary>
          <p>Test rapide dans un terminal (doit renvoyer la liste des outils) :</p>${code("mcpTest", test)}
          <ul>
            <li><b>« Connexion refusée »</b> : le MCP n'est pas actif, le launcher est fermé, ou le port est différent.</li>
            <li><b>« 401 / jeton invalide »</b> : le jeton est faux ou a été régénéré.</li>
            <li><b>Le téléphone ne se connecte pas</b> : même Wi-Fi ? option réseau local cochée ? pare-feu Windows autorisé ? Certains Wi-Fi d'invités ou publics bloquent les connexions entre appareils.</li>
            <li><b>« Port indisponible »</b> : un autre programme utilise ce port, change-le plus haut.</li>
          </ul>
        </details>

        <details><summary>7. Sécurité</summary>
          <ul>
            <li>Par défaut, seul ce PC peut se connecter (adresse 127.0.0.1).</li>
            <li>Avec l'accès réseau local, quiconque connaît le jeton et est sur ton réseau peut contrôler le launcher : utilise un réseau de confiance.</li>
            <li>Les réglages MCP ne peuvent être changés que depuis cette page, jamais par l'IA.</li>
            <li>Avec l'accès Internet, l'adresse est aléatoire mais le jeton reste ton seul verrou : ne le partage jamais, et désactive l'accès Internet quand tu ne t'en sers pas.</li>
            <li>Le partage d'écran ne montre que la fenêtre Minecraft. Les commandes tactiles n'agissent que si cette option est cochée, et tout est relâché dès que le téléphone se déconnecte.</li>
            <li>Désactive le MCP quand tu ne t'en sers pas.</li>
          </ul>
        </details>
      </div>`;
  };

  const render = () => {
    if (!panel || !info) return;
    const i = info, live = i.enabled && i.running;
    const state = i.error ? `<p class="mcp-state bad">${esc(i.error)}</p>`
      : live ? `<p class="mcp-state ok">Actif sur ${esc(i.local_url)}${i.running_lan && i.lan_url ? ` · réseau local : ${esc(i.lan_url)}` : ""}</p>`
      : `<p class="mcp-state">Désactivé</p>`;
    panel.innerHTML = `
      <h3>Contrôle à distance (MCP)</h3>
      <p class="muted">Le MCP permet à une IA (Claude, Cursor…) ou à l'application mobile Solvarix de piloter ce launcher : voir les infos, lancer une instance, installer des mods… Désactivé par défaut.</p>
      <label class="check"><input type="checkbox" id="mcpOn" ${i.enabled ? "checked" : ""}> Activer le MCP</label>
      <label class="check"><input type="checkbox" id="mcpLan" ${i.lan ? "checked" : ""}> Autoriser les appareils du réseau local (téléphone sur le même Wi-Fi)</label>
      <label class="check"><input type="checkbox" id="mcpTun" ${i.tunnel ? "checked" : ""}> Accès depuis Internet, sans Wi-Fi (tunnel Cloudflare)</label>
      <label class="check"><input type="checkbox" id="mcpStream" ${i.stream ? "checked" : ""}> Partager l'écran de Minecraft vers le téléphone (la fenêtre du jeu seulement)</label>
      <label class="check"><input type="checkbox" id="mcpCtl" ${i.control ? "checked" : ""} ${i.stream ? "" : "disabled"}> Autoriser les commandes tactiles (clavier et souris du jeu)</label>
      <label>Port<input type="number" id="mcpPort" min="1024" max="65535" value="${i.port}" style="width:110px"></label>
      ${i.tunnel ? (i.tunnel_url ? `<p class="mcp-state ${i.tunnel_ready ? "ok" : ""}">Internet : ${esc(i.tunnel_url)}${i.tunnel_ready ? "" : " (propagation en cours, jusqu'à 2 minutes…)"}${i.tunnel_error ? `<br><span class="bad">${esc(i.tunnel_error)}</span>` : ""}</p>` : i.tunnel_error ? `<p class="mcp-state bad">${esc(i.tunnel_error)}</p>` : `<p class="mcp-state">Internet : ouverture du tunnel…</p>`) : ""}
      ${state}${msg ? `<p class="mcp-state bad">${esc(msg)}</p>` : ""}
      ${live ? tutorial(i) : `<p class="muted small">Active le MCP pour afficher ton adresse, ton jeton et le tutoriel pas à pas.</p>`}`;
    if (i.tunnel && i.tunnel_url && !i.tunnel_ready && !i.tunnel_error && polls < 40) { polls++; setTimeout(async () => { try { info = await inv("mcp_info"); render(); } catch (e) { /* ignoré */ } }, 4000); }
    const apply = async () => {
      msg = ""; polls = 0;
      try {
        info = await inv("mcp_configure", { enabled: panel.querySelector("#mcpOn").checked, port: +panel.querySelector("#mcpPort").value || 47800, lan: panel.querySelector("#mcpLan").checked });
        if (info.enabled) info = await inv("mcp_set_opts", { tunnel: panel.querySelector("#mcpTun").checked, stream: panel.querySelector("#mcpStream").checked, control: panel.querySelector("#mcpCtl").checked });
      }
      catch (e) { msg = String(e); try { info = await inv("mcp_info"); } catch (e2) { /* ignoré */ } }
      render();
    };
    ["#mcpOn", "#mcpLan", "#mcpPort", "#mcpTun", "#mcpStream", "#mcpCtl"].forEach((s) => { panel.querySelector(s).onchange = apply; });
    panel.querySelectorAll("[data-copy]").forEach((b) => { b.onclick = () => copyText(panel.querySelector("#" + b.dataset.copy).textContent, b); });
    panel.querySelectorAll("[data-copytext]").forEach((b) => { b.onclick = () => copyText(b.dataset.copytext, b); });
    panel.querySelectorAll("[data-url]").forEach((a) => { a.onclick = (e) => { e.preventDefault(); inv("open_url", { url: a.dataset.url }).catch(() => {}); }; });
    const show = panel.querySelector("#mcpShow"); if (show) show.onclick = () => { showTok = !showTok; render(); };
    const regen = panel.querySelector("#mcpRegen");
    if (regen) regen.onclick = async () => { if (!confirm("Générer un nouveau jeton ? Les appareils déjà connectés devront être reconfigurés.")) return; info = await inv("mcp_regen_token"); render(); };
  };

  const init = async () => {
    const cols = document.querySelector("#page-settings .cols");
    if (!cols || document.getElementById("mcpPanel")) return;
    panel = document.createElement("div"); panel.id = "mcpPanel"; panel.className = "glass panel mcp-panel";
    cols.after(panel);
    try { info = await inv("mcp_info"); render(); } catch (e) { panel.innerHTML = "<h3>Contrôle à distance (MCP)</h3><p class=\"muted\">Indisponible dans cette version.</p>"; }
    document.querySelector('#nav [data-page="settings"]')?.addEventListener("click", async () => { try { info = await inv("mcp_info"); render(); } catch (e) { /* ignoré */ } });
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init); else init();
})();