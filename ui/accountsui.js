// Multi-comptes : liste dans le panneau du compte + achat d'un emplacement dans la Boutique (1 par mois).
(() => {
  const SX = window.Solvarix;
  if (!SX || !window.Shop) return;
  const { call, esc, toast } = SX;
  const PRICE = 200;
  let data = null;

  // Une liste par emplacement : le panneau du compte (#pMs) et la page Parametres > Compte (ligne des boutons de #msLogin).
  let flyBox = null, setBox = null;
  const makeBox = () => { const b = document.createElement("div"); b.className = "prow accbox"; b.addEventListener("click", onClick); return b; };
  function attach() {
    const pm = document.querySelector("#pMs");
    if (pm && !(flyBox && flyBox.isConnected)) { flyBox = makeBox(); pm.before(flyBox); load(); }
    const row = document.querySelector("#msLogin")?.closest(".btns");
    if (row && !(setBox && setBox.isConnected)) { setBox = makeBox(); row.after(setBox); load(); }
  }
  new MutationObserver(attach).observe(document.body, { childList: true, subtree: true });
  attach();

  function draw() {
    if (!data) return;
    const rows = data.accounts.map((a) => `<div style="display:flex;gap:6px;align-items:center;margin-bottom:4px">
      <span style="flex:1">${esc(a.name)} <span class="muted small">${a.microsoft ? "Microsoft" : "Hors-ligne"}${a.active ? " Â· actif" : ""}</span></span>
      ${a.active ? "" : `<button data-acc="switch" data-key="${esc(a.key)}">Utiliser</button><button data-acc="remove" data-key="${esc(a.key)}">Retirer</button>`}</div>`).join("");
    const msAdd = data.used < data.max ? `<button data-acc="ms-add" style="margin-bottom:6px">Ajouter un compte Microsoft</button>` : "";
    const add = data.used < data.max
      ? `<div style="display:flex;gap:6px"><input class="accNick" maxlength="16" placeholder="Nouveau pseudo hors-ligne" autocomplete="off" style="flex:1;min-width:0"><button data-acc="add">Ajouter</button></div>`
      : `<div class="muted small">Limite atteinte. Emplacement en plus dans la Boutique.</div>`;
    const html = `<div class="muted small">Comptes : ${data.used} / ${data.max}</div>${rows}${msAdd}${add}`;
    for (const b of [flyBox, setBox]) if (b && b.isConnected) b.innerHTML = html;
  }
  async function load() {
    try { data = await call("accounts_list"); draw(); } catch (e) { /* call() affiche l'erreur */ }
  }
  async function apply(cmd, args) {
    try { data = await call(cmd, args); await SX.loadState(); draw(); } catch (e) { /* idem */ }
  }
  function onClick(e) {
    const b = e.target.closest("button[data-acc]"); if (!b) return;
    if (b.dataset.acc === "ms-add") { if (window.msLogin) window.msLogin(true).then(load); return; }
    if (b.dataset.acc === "add") apply("account_add_offline", { name: e.currentTarget.querySelector(".accNick").value.trim() });
    else apply(b.dataset.acc === "switch" ? "account_switch" : "account_remove", { key: b.dataset.key });
  }
  document.querySelector("#acct")?.addEventListener("click", load);

  window.Shop.addTab({
    id: "accounts", label: "Comptes", visible: () => true,
    view: () => {
      if (!data) { load().then(() => data && window.dispatchEvent(new Event("rix-changed"))); return '<p class="muted small">Chargement…</p>'; }
      const btn = data.can_buy ? `<button class="primary" data-slot="buy">Acheter (${PRICE} Rix)</button>` : "<button disabled>Déjà acheté ce mois-ci</button>";
      return `<div class="sh-sec"><h3>Emplacement de compte</h3><span class="muted small">1 achat par mois, définitif.</span></div>
        <p>Tu utilises ${data.used} emplacement(s) sur ${data.max}.</p>${btn}`;
    },
  });
  let buying = false;
  document.addEventListener("click", async (e) => {
    if (!e.target.closest('[data-slot="buy"]') || buying) return;
    if (window.Rix.isDev()) return toast("Achat d'emplacement indisponible en mode développeur.", "err");
    if (!window.Rix.canPay(PRICE)) return toast(`Il te manque ${PRICE - window.Rix.balance()} Rix.`);
    buying = true;
    try {
      if (!window.Rix.pay(PRICE, "Emplacement de compte")) return toast("Achat impossible : solde insuffisant.");
      try { data = await call("account_slot_buy"); toast("Emplacement ajouté !", "ok"); }
      catch (err) { window.Rix.grant(PRICE, "remboursement : emplacement de compte"); }
      window.dispatchEvent(new Event("rix-changed"));
    } finally { buying = false; }
  });
  load();
})();
