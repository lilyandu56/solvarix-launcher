//! Serveur MCP (Model Context Protocol) intégré au launcher.
//! Il permet de piloter Solvarix depuis une IA (Claude, Cursor, VS Code…) ou depuis l'application mobile Solvarix.
//! Transport : HTTP « streamable » (POST /mcp, JSON-RPC 2.0), protégé par un jeton (Bearer). Désactivé par défaut,
//! activable dans Paramètres. Par défaut il n'écoute que sur 127.0.0.1 ; l'option « réseau local » l'ouvre au Wi-Fi.

use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{Query, Request, State as AxState, WebSocketUpgrade};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Listener, Manager};
use tokio::sync::oneshot;

use super::{AppState, Res};

const COMMANDS_JSON: &str = include_str!("mcp_commands.json");
const DEFAULT_PORT: u16 = 47800;

type Pending = Mutex<HashMap<String, oneshot::Sender<Result<Value, String>>>>;
struct Running { handle: tauri::async_runtime::JoinHandle<()>, port: u16, lan: bool }

fn pending() -> &'static Pending { static P: OnceLock<Pending> = OnceLock::new(); P.get_or_init(Default::default) }
fn logs() -> &'static Mutex<VecDeque<String>> { static L: OnceLock<Mutex<VecDeque<String>>> = OnceLock::new(); L.get_or_init(Default::default) }
fn game() -> &'static Mutex<Map<String, Value>> { static G: OnceLock<Mutex<Map<String, Value>>> = OnceLock::new(); G.get_or_init(Default::default) }
fn server() -> &'static Mutex<Option<Running>> { static S: OnceLock<Mutex<Option<Running>>> = OnceLock::new(); S.get_or_init(Default::default) }
fn last_err() -> &'static Mutex<String> { static E: OnceLock<Mutex<String>> = OnceLock::new(); E.get_or_init(Default::default) }
/// File d'événements à relayer vers le téléphone (lue par l'outil MCP poll_events, bornée à 200).
fn events() -> &'static Mutex<VecDeque<Value>> { static Q: OnceLock<Mutex<VecDeque<Value>>> = OnceLock::new(); Q.get_or_init(Default::default) }
fn push_event(name: &str, payload: &str) {
    let v = serde_json::from_str::<Value>(payload).unwrap_or_else(|_| Value::String(payload.to_string()));
    let mut q = events().lock().unwrap();
    if q.len() >= 200 { q.pop_front(); }
    q.push_back(json!({"event": name, "payload": v}));
}

fn push_log(line: String) {
    let mut l = logs().lock().unwrap();
    if l.len() >= 600 { l.pop_front(); }
    l.push_back(line);
}
fn set_game(k: &str, v: Value) { game().lock().unwrap().insert(k.to_string(), v); }

/// Écoute les événements du launcher (journal, état du jeu) pour pouvoir les relire via MCP.
fn listen_events(app: &AppHandle) {
    app.listen("log", |e| {
        let p = e.payload();
        push_log(serde_json::from_str::<Value>(p).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_else(|| p.to_string()));
    });
    app.listen("game-started", |e| {
        push_event("game-started", e.payload());
        let name = serde_json::from_str::<Value>(e.payload()).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        set_game("state", json!("running")); set_game("instance", json!(name)); set_game("last_error", Value::Null); set_game("exit_code", Value::Null);
        push_log(format!("Jeu lancé : {name}"));
    });
    app.listen("game-exit", |e| {
        push_event("game-exit", e.payload());
        let code = serde_json::from_str::<Value>(e.payload()).unwrap_or(Value::Null);
        set_game("state", json!("exited")); set_game("exit_code", code.clone());
        push_log(format!("Jeu fermé (code {code})"));
    });
    app.listen("game-error", |e| {
        push_event("game-error", e.payload());
        let m = serde_json::from_str::<Value>(e.payload()).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_else(|| e.payload().to_string());
        set_game("state", json!("error")); set_game("last_error", json!(m.clone()));
        push_log(format!("Erreur : {m}"));
    });
    app.listen("progress", |e| {
        push_event("progress", e.payload());
        set_game("progress", serde_json::from_str::<Value>(e.payload()).unwrap_or(Value::Null));
    });
}

// ───────────────────────── configuration ─────────────────────────

fn new_token() -> String {
    let s = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
    format!("sx_{}", &s[..40])
}

fn token(st: &AppState) -> String {
    let cur = st.cfg().extra.get("mcp_token").and_then(Value::as_str).unwrap_or("").to_string();
    if cur.len() >= 24 { return cur; }
    let t = new_token();
    let t2 = t.clone();
    let _ = st.edit(|c| { c.extra.insert("mcp_token".into(), json!(t2)); });
    t
}

fn port_of(c: &super::config::Config) -> u16 {
    c.extra.get("mcp_port").and_then(Value::as_u64).filter(|p| (1024..=65535).contains(p)).map(|p| p as u16).unwrap_or(DEFAULT_PORT)
}

fn local_ip() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?; // aucun paquet envoyé : sert seulement à connaître l'interface réseau utilisée
    Some(s.local_addr().ok()?.ip().to_string())
}

pub fn info(app: &AppHandle) -> Value {
    let st = app.state::<AppState>();
    let c = st.cfg();
    let port = port_of(&c);
    let ip = local_ip();
    let running = server().lock().unwrap().as_ref().map(|r| (r.port, r.lan));
    json!({
        "enabled": c.opt_bool("mcp_enabled", false),
        "port": port,
        "lan": c.opt_bool("mcp_lan", false),
        "running": running.is_some(),
        "running_lan": running.map(|r| r.1).unwrap_or(false),
        "tunnel": c.opt_bool("mcp_tunnel", false),
        "tunnel_url": super::tunnel::url(),
        "tunnel_ready": super::tunnel::ready(),
        "tunnel_error": super::tunnel::last_error(),
        "stream": c.opt_bool("mcp_stream", false),
        "control": c.opt_bool("mcp_control", false),
        "game_window": super::stream::game_window_open(),
        "token": token(&st),
        "error": last_err().lock().unwrap().clone(),
        "local_url": format!("http://127.0.0.1:{port}/mcp"),
        "lan_url": ip.as_ref().map(|ip| format!("http://{ip}:{port}/mcp")),
        "ip": ip,
        "host": std::env::var("COMPUTERNAME").unwrap_or_default(),
        "version": super::config::VERSION,
    })
}

#[tauri::command]
pub fn mcp_info(app: AppHandle) -> Value { info(&app) }

#[tauri::command]
pub async fn mcp_configure(app: AppHandle, enabled: bool, port: u16, lan: bool) -> Res<Value> {
    if !(1024..=65535).contains(&port) { return Err("Port invalide : choisis un nombre entre 1024 et 65535.".into()); }
    {
        let st = app.state::<AppState>();
        st.edit(|c| {
            c.extra.insert("mcp_enabled".into(), json!(enabled));
            c.extra.insert("mcp_port".into(), json!(port));
            c.extra.insert("mcp_lan".into(), json!(lan));
        })?;
    }
    if enabled {
        start(&app, port, lan).await?;
        if app.state::<AppState>().cfg().opt_bool("mcp_tunnel", false) { let _ = super::tunnel::start(port).await; }
    } else { stop(); super::tunnel::stop(); set_last_err(""); }
    Ok(info(&app))
}

/// Options avancées : accès depuis Internet (tunnel), partage de l'écran du jeu, commandes tactiles.
#[tauri::command]
pub async fn mcp_set_opts(app: AppHandle, tunnel: bool, stream: bool, control: bool) -> Res<Value> {
    let port = {
        let st = app.state::<AppState>();
        st.edit(|c| {
            c.extra.insert("mcp_tunnel".into(), json!(tunnel));
            c.extra.insert("mcp_stream".into(), json!(stream));
            c.extra.insert("mcp_control".into(), json!(control && stream));
        })?;
        port_of(&st.cfg())
    };
    let running = server().lock().unwrap().is_some();
    if tunnel && running { super::tunnel::start(port).await?; } else if !tunnel { super::tunnel::stop(); }
    Ok(info(&app))
}

#[tauri::command]
pub fn mcp_regen_token(app: AppHandle) -> Res<Value> {
    {
        let st = app.state::<AppState>();
        let t = new_token();
        st.edit(|c| { c.extra.insert("mcp_token".into(), json!(t)); })?;
    }
    Ok(info(&app))
}

/// Réponse du webview à un appel `ui_invoke`.
#[tauri::command]
pub fn mcp_result(id: String, ok: bool, value: Value) {
    let tx = pending().lock().unwrap().remove(&id);
    if let Some(tx) = tx {
        let _ = tx.send(if ok { Ok(value) } else { Err(value.as_str().map(String::from).unwrap_or_else(|| value.to_string())) });
    }
}

fn set_last_err(m: &str) { *last_err().lock().unwrap() = m.to_string(); }

pub fn autostart(app: &AppHandle) {
    listen_events(app);
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        let (en, port, lan) = {
            let st = a.state::<AppState>();
            let c = st.cfg();
            (c.opt_bool("mcp_enabled", false), port_of(&c), c.opt_bool("mcp_lan", false))
        };
        if en {
            match start(&a, port, lan).await {
                Ok(()) => { if a.state::<AppState>().cfg().opt_bool("mcp_tunnel", false) { let _ = super::tunnel::start(port).await; } }
                Err(e) => set_last_err(&e),
            }
        }
    });
}

// ───────────────────────── serveur HTTP ─────────────────────────

#[derive(Clone)]
struct Ctx { app: AppHandle }

pub fn stop() {
    if let Some(r) = server().lock().unwrap().take() { r.handle.abort(); }
}

pub async fn start(app: &AppHandle, port: u16, lan: bool) -> Res<()> {
    stop();
    tokio::time::sleep(Duration::from_millis(150)).await; // laisse le port se libérer
    { let st = app.state::<AppState>(); let _ = token(&st); }
    let ip: [u8; 4] = if lan { [0, 0, 0, 0] } else { [127, 0, 0, 1] };
    let listener = match tokio::net::TcpListener::bind(SocketAddr::from((ip, port))).await {
        Ok(l) => l,
        Err(e) => {
            let m = format!("Port {port} indisponible ({e}). Choisis un autre port.");
            set_last_err(&m);
            return Err(m);
        }
    };
    set_last_err("");
    let router = Router::new()
        .route("/", get(root))
        .route("/mcp", get(not_allowed).post(mcp_post).delete(session_end))
        .route("/ws", get(ws_handler))
        .layer(middleware::from_fn(cors))
        .with_state(Ctx { app: app.clone() });
    let handle = tauri::async_runtime::spawn(async move { let _ = axum::serve(listener, router).await; });
    *server().lock().unwrap() = Some(Running { handle, port, lan });
    Ok(())
}

async fn cors(req: Request, next: Next) -> Response {
    let pre = req.method() == Method::OPTIONS;
    let mut res = if pre { StatusCode::NO_CONTENT.into_response() } else { next.run(req).await };
    let h = res.headers_mut();
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    h.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, HeaderValue::from_static("authorization, content-type, accept, mcp-session-id, mcp-protocol-version, x-solvarix-token"));
    h.insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("GET, POST, DELETE, OPTIONS"));
    h.insert(header::ACCESS_CONTROL_EXPOSE_HEADERS, HeaderValue::from_static("mcp-session-id"));
    h.insert("access-control-allow-private-network", HeaderValue::from_static("true"));
    res
}

fn json_resp(v: Value) -> Response {
    ([(header::CONTENT_TYPE, "application/json; charset=utf-8")], v.to_string()).into_response()
}

async fn root(AxState(ctx): AxState<Ctx>) -> Response {
    json_resp(json!({"name": "Solvarix", "mcp": "/mcp", "auth": "Bearer", "version": super::config::VERSION, "playing": ctx.app.state::<AppState>().playing.load(Ordering::Relaxed)}))
}
/// WebSocket : image de Minecraft + commandes tactiles (jeton dans ?token= car un navigateur ne peut pas ajouter d'en-tête).
async fn ws_handler(AxState(ctx): AxState<Ctx>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, ws: WebSocketUpgrade) -> Response {
    if !authorized_with(&ctx.app, &headers, q.get("token").map(String::as_str)) {
        tokio::time::sleep(Duration::from_millis(400)).await;
        return (StatusCode::UNAUTHORIZED, "Jeton invalide ou manquant").into_response();
    }
    let app = ctx.app.clone();
    ws.on_upgrade(move |sock| super::stream::session(app, sock))
}
async fn not_allowed() -> Response { StatusCode::METHOD_NOT_ALLOWED.into_response() }
async fn session_end() -> Response { StatusCode::OK.into_response() }

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

fn authorized(app: &AppHandle, h: &HeaderMap) -> bool { authorized_with(app, h, None) }

fn authorized_with(app: &AppHandle, h: &HeaderMap, query_token: Option<&str>) -> bool {
    let want = token(&app.state::<AppState>());
    let got = h.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(str::trim)
        .or_else(|| h.get("x-solvarix-token").and_then(|v| v.to_str().ok()))
        .or(query_token);
    matches!(got, Some(g) if ct_eq(g.as_bytes(), want.as_bytes()))
}

async fn mcp_post(AxState(ctx): AxState<Ctx>, headers: HeaderMap, body: Bytes) -> Response {
    if !authorized(&ctx.app, &headers) {
        tokio::time::sleep(Duration::from_millis(400)).await; // freine les essais de jetons
        return (StatusCode::UNAUTHORIZED, [(header::WWW_AUTHENTICATE, "Bearer")], "Jeton invalide ou manquant").into_response();
    }
    let v: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return json_resp(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "JSON invalide"}})),
    };
    if let Some(batch) = v.as_array() {
        let mut out = Vec::new();
        for m in batch { if let Some(r) = handle(&ctx.app, m.clone()).await { out.push(r); } }
        return if out.is_empty() { StatusCode::ACCEPTED.into_response() } else { json_resp(Value::Array(out)) };
    }
    match handle(&ctx.app, v).await {
        Some(r) => json_resp(r),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

async fn handle(app: &AppHandle, msg: Value) -> Option<Value> {
    let id = msg.get("id").cloned()?; // pas d'id = notification : aucune réponse
    let method = msg.get("method").and_then(Value::as_str)?.to_string();
    let params = msg.get("params").cloned().unwrap_or(json!({}));
    let res: Result<Value, (i32, String)> = match method.as_str() {
        "initialize" => {
            let want = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("2025-03-26");
            let ver = if ["2024-11-05", "2025-03-26", "2025-06-18"].contains(&want) { want } else { "2025-06-18" };
            Ok(json!({
                "protocolVersion": ver,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "solvarix", "title": "Solvarix Launcher", "version": super::config::VERSION},
                "instructions": "Pilote le launcher Minecraft Solvarix. Commence par launcher_status et list_instances. Pour tout le reste : list_commands puis invoke_command."
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools()})),
        "tools/call" => call_tool(app, params).await,
        _ => Err((-32601, format!("Méthode inconnue : {method}"))),
    };
    Some(match res {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err((c, m)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": c, "message": m}}),
    })
}

async fn call_tool(app: &AppHandle, params: Value) -> Result<Value, (i32, String)> {
    let name = params.get("name").and_then(Value::as_str).ok_or((-32602, "Nom d'outil manquant".to_string()))?.to_string();
    let args = params.get("arguments").cloned().unwrap_or(json!({}));
    let (v, is_err) = match run_tool(app, &name, &args).await { Ok(v) => (v, false), Err(e) => (Value::String(e), true) };
    let text = match &v { Value::String(s) => s.clone(), _ => serde_json::to_string_pretty(&v).unwrap_or_default() };
    Ok(json!({"content": [{"type": "text", "text": text}], "isError": is_err}))
}

// ───────────────────────── outils ─────────────────────────

fn tool(name: &str, desc: &str, props: Value, req: &[&str]) -> Value {
    json!({"name": name, "description": desc, "inputSchema": {"type": "object", "properties": props, "required": req}})
}

fn tools() -> Vec<Value> {
    let name = json!({"type": "string", "description": "Nom exact de l'instance (voir list_instances)"});
    let kind = json!({"type": "string", "enum": ["mod", "resourcepack", "shader"], "description": "mod = mods, resourcepack = packs de textures, shader = shaders"});
    vec![
        tool("launcher_status", "État du launcher : version, jeu en cours, instance sélectionnée, compte connecté, progression du téléchargement, dernière erreur ou code de sortie du jeu.", json!({}), &[]),
        tool("list_instances", "Liste les instances (installations de Minecraft) avec leur version, loader et RAM, et indique l'instance sélectionnée.", json!({}), &[]),
        tool("launch_instance", "Lance Minecraft avec une instance du PC. Optionnel : world = dossier d'un monde à ouvrir directement. Suis ensuite l'avancement avec launcher_status et get_logs.", json!({"name": name, "world": {"type": "string", "description": "Dossier du monde à ouvrir (facultatif)"}}), &["name"]),
        tool("stop_game", "Ferme le jeu en cours.", json!({}), &[]),
        tool("select_instance", "Sélectionne l'instance affichée par défaut dans le launcher.", json!({"name": name}), &["name"]),
        tool("poll_events", "Événements récents du launcher (progression, lancement et fin du jeu, erreurs). Vide la file à chaque appel.", json!({}), &[]),
        tool("get_logs", "Dernières lignes du journal de lancement et du jeu.", json!({"lines": {"type": "integer", "description": "Nombre de lignes (défaut 100, max 600)"}}), &[]),
        tool("create_instance", "Crée une instance. loader : vanilla, fabric, solvarix, quilt, forge, neoforge… (voir list_loader_versions). ram en Mo.", json!({"name": {"type": "string"}, "mc_version": {"type": "string", "description": "ex. 1.21.4 (voir list_minecraft_versions)"}, "loader": {"type": "string"}, "ram": {"type": "integer", "description": "Mémoire en Mo (défaut 4096)"}, "auto": {"type": "boolean"}}), &["name", "mc_version"]),
        tool("update_instance", "Modifie les réglages d'une instance (patch = objet JSON des champs à changer, ex. {\"ram\": 6144}).", json!({"name": name, "patch": {"type": "object"}}), &["name", "patch"]),
        tool("delete_instance", "Supprime une instance. Destructif : confirm doit valoir true.", json!({"name": name, "confirm": {"type": "boolean"}}), &["name", "confirm"]),
        tool("list_minecraft_versions", "Liste les versions de Minecraft disponibles.", json!({}), &[]),
        tool("list_loader_versions", "Liste les versions disponibles d'un loader (fabric, forge, neoforge, quilt…).", json!({"loader": {"type": "string"}}), &["loader"]),
        tool("list_files", "Liste les mods, packs de textures ou shaders installés dans une instance.", json!({"name": name, "kind": kind}), &["name", "kind"]),
        tool("toggle_file", "Active ou désactive un mod / pack / shader (file = nom du fichier donné par list_files).", json!({"name": name, "kind": kind, "file": {"type": "string"}}), &["name", "kind", "file"]),
        tool("delete_file", "Supprime un mod / pack / shader. Destructif : confirm doit valoir true.", json!({"name": name, "kind": kind, "file": {"type": "string"}, "confirm": {"type": "boolean"}}), &["name", "kind", "file", "confirm"]),
        tool("search_content", "Cherche des mods, packs de textures ou shaders (Modrinth) compatibles avec l'instance.", json!({"name": name, "query": {"type": "string"}, "kind": kind, "offset": {"type": "integer"}}), &["name", "query", "kind"]),
        tool("install_content", "Installe un mod / pack / shader trouvé avec search_content (project_id = identifiant du résultat).", json!({"name": name, "project_id": {"type": "string"}, "kind": kind}), &["name", "project_id", "kind"]),
        tool("update_content", "Met à jour tous les mods / packs / shaders d'une instance.", json!({"name": name, "kind": kind}), &["name", "kind"]),
        tool("list_worlds", "Liste les mondes d'une instance.", json!({"name": name}), &["name"]),
        tool("backup_worlds", "Sauvegarde les mondes d'une instance.", json!({"name": name}), &["name"]),
        tool("list_screenshots", "Liste les captures d'écran d'une instance.", json!({"name": name}), &["name"]),
        tool("list_servers", "Liste les serveurs Minecraft enregistrés dans le launcher.", json!({}), &[]),
        tool("get_news", "Actualités Minecraft / Solvarix affichées sur l'accueil.", json!({"force": {"type": "boolean"}}), &[]),
        tool("get_settings", "Réglages du launcher (thème, options, compte sans jetons).", json!({}), &[]),
        tool("set_setting", "Change un réglage du launcher (clé/valeur, comme dans Paramètres).", json!({"key": {"type": "string"}, "value": {}}), &["key", "value"]),
        tool("list_commands", "Liste toutes les commandes internes du launcher (nom + arguments). Permet de tout faire avec invoke_command.", json!({"filter": {"type": "string", "description": "Texte à chercher dans le nom"}}), &[]),
        tool("invoke_command", "Appelle n'importe quelle commande interne du launcher (voir list_commands). Les arguments sont en camelCase. Les commandes destructives demandent confirm=true. Nécessite que la fenêtre Solvarix soit ouverte sur le PC.", json!({"command": {"type": "string"}, "args": {"type": "object"}, "confirm": {"type": "boolean"}}), &["command"]),
    ]
}

fn s(a: &Value, k: &str) -> Result<String, String> {
    a.get(k).and_then(Value::as_str).map(str::to_string).filter(|x| !x.is_empty()).ok_or_else(|| format!("Argument « {k} » manquant"))
}
fn so(a: &Value, k: &str) -> Option<String> { a.get(k).and_then(Value::as_str).map(str::to_string).filter(|x| !x.is_empty()) }
fn confirmed(a: &Value) -> Result<(), String> {
    if a.get("confirm").and_then(Value::as_bool) == Some(true) { Ok(()) } else { Err("Action destructive : redemande avec confirm=true après accord de l'utilisateur.".into()) }
}

fn redact(mut v: Value) -> Value {
    if let Some(o) = v.get_mut("config").and_then(Value::as_object_mut) { o.remove("mcp_token"); }
    if let Some(o) = v.as_object_mut() { o.remove("mcp_token"); }
    v
}

fn status(app: &AppHandle) -> Value {
    let st = app.state::<AppState>();
    let c = st.cfg();
    let g = game().lock().unwrap().clone();
    json!({
        "version": super::config::VERSION,
        "playing": st.playing.load(Ordering::Relaxed),
        "playing_instance": st.playing_name.lock().unwrap().clone(),
        "selected_instance": c.last,
        "account": c.public().get("account").cloned().unwrap_or(Value::Null),
        "instances_count": c.instances.len(),
        "game": Value::Object(g),
        "window_open": app.get_webview_window("main").is_some(),
    })
}

/// Exécute une commande Tauri du launcher via la fenêtre principale (donne accès à toutes les commandes).
async fn ui_invoke(app: &AppHandle, cmd: &str, args: Value) -> Result<Value, String> {
    let win = app.get_webview_window("main").ok_or("La fenêtre Solvarix est fermée : ouvre le launcher sur le PC.")?;
    let id = uuid::Uuid::new_v4().to_string();
    let (tx, rx) = oneshot::channel();
    pending().lock().unwrap().insert(id.clone(), tx);
    let idj = serde_json::to_string(&id).map_err(|e| e.to_string())?;
    let js = format!(
        "(async()=>{{const T=window.__TAURI__.core;try{{const v=await T.invoke({c},{a});await T.invoke('mcp_result',{{id:{i},ok:true,value:v===undefined?null:v}});}}catch(e){{await T.invoke('mcp_result',{{id:{i},ok:false,value:String((e&&e.message)||e)}});}}}})();",
        c = serde_json::to_string(cmd).map_err(|e| e.to_string())?, a = args, i = idj
    );
    if let Err(e) = win.eval(&js) {
        pending().lock().unwrap().remove(&id);
        return Err(format!("Impossible de joindre la fenêtre du launcher : {e}"));
    }
    match tokio::time::timeout(Duration::from_secs(300), rx).await {
        Ok(Ok(r)) => r,
        Ok(Err(_)) => Err("Appel annulé".into()),
        Err(_) => { pending().lock().unwrap().remove(&id); Err("Délai dépassé (5 min)".into()) }
    }
}

async fn run_tool(app: &AppHandle, name: &str, a: &Value) -> Result<Value, String> {
    match name {
        "launcher_status" => Ok(status(app)),
        "list_instances" => { let c = app.state::<AppState>().cfg(); Ok(json!({"selected": c.last, "instances": c.instances})) }
        "launch_instance" => {
            let n = s(a, "name")?;
            if app.state::<AppState>().cfg().find(&n).is_none() { return Err(format!("Instance « {n} » introuvable (voir list_instances).")); }
            if app.state::<AppState>().playing.load(Ordering::Relaxed) { return Err("Un jeu est déjà en cours (utilise stop_game pour le fermer).".into()); }
            super::play(app.clone(), app.state::<AppState>(), n.clone(), so(a, "world"))?;
            Ok(json!({"ok": true, "message": format!("Lancement de « {n} » demandé. Suis l'avancement avec launcher_status et get_logs.")}))
        }
        "stop_game" => { super::kill_game(app.state::<AppState>()); Ok(json!({"ok": true})) }
        "select_instance" => { super::select_instance(app.state::<AppState>(), s(a, "name")?)?; Ok(json!({"ok": true})) }
        "poll_events" => { let v: Vec<Value> = events().lock().unwrap().drain(..).collect(); Ok(json!({"events": v})) }
        "get_logs" => {
            let n = a.get("lines").and_then(Value::as_u64).unwrap_or(100).min(600) as usize;
            let l = logs().lock().unwrap();
            let v: Vec<String> = l.iter().rev().take(n).rev().cloned().collect();
            Ok(json!({"lines": v}))
        }
        "create_instance" => {
            let ver = so(a, "mc_version").or_else(|| so(a, "mcVersion")).ok_or("Argument « mc_version » manquant")?;
            ui_invoke(app, "create_instance", json!({"name": s(a, "name")?, "mcVersion": ver, "loader": so(a, "loader").unwrap_or_else(|| "vanilla".into()),
                "ram": a.get("ram").and_then(Value::as_u64).unwrap_or(4096), "auto": a.get("auto").and_then(Value::as_bool).unwrap_or(false)})).await
        }
        "update_instance" => ui_invoke(app, "update_instance", json!({"name": s(a, "name")?, "patch": a.get("patch").cloned().unwrap_or(json!({}))})).await,
        "delete_instance" => { confirmed(a)?; ui_invoke(app, "delete_instance", json!({"name": s(a, "name")?})).await }
        "list_minecraft_versions" => ui_invoke(app, "versions", json!({})).await,
        "list_loader_versions" => ui_invoke(app, "loader_versions", json!({"loader": s(a, "loader")?})).await,
        "list_files" => ui_invoke(app, "local_files", json!({"name": s(a, "name")?, "kind": s(a, "kind")?})).await,
        "toggle_file" => ui_invoke(app, "toggle_file", json!({"name": s(a, "name")?, "kind": s(a, "kind")?, "file": s(a, "file")?})).await,
        "delete_file" => { confirmed(a)?; ui_invoke(app, "delete_file", json!({"name": s(a, "name")?, "kind": s(a, "kind")?, "file": s(a, "file")?})).await }
        "search_content" => ui_invoke(app, "mr_search", json!({"name": s(a, "name")?, "query": s(a, "query")?, "kind": s(a, "kind")?, "offset": a.get("offset").and_then(Value::as_u64).unwrap_or(0)})).await,
        "install_content" => ui_invoke(app, "mr_install", json!({"name": s(a, "name")?, "pid": s(a, "project_id")?, "kind": s(a, "kind")?})).await,
        "update_content" => ui_invoke(app, "mr_update_all", json!({"name": s(a, "name")?, "kind": s(a, "kind")?})).await,
        "list_worlds" => ui_invoke(app, "worlds_list", json!({"name": s(a, "name")?})).await,
        "backup_worlds" => ui_invoke(app, "backup_worlds", json!({"name": s(a, "name")?})).await,
        "list_screenshots" => ui_invoke(app, "shots_list", json!({"name": s(a, "name")?})).await,
        "list_servers" => ui_invoke(app, "srv_list", json!({})).await,
        "get_news" => ui_invoke(app, "news", json!({"force": a.get("force").and_then(Value::as_bool).unwrap_or(false)})).await,
        "get_settings" => Ok(redact(super::get_state(app.state::<AppState>()))),
        "set_setting" => {
            let k = s(a, "key")?;
            if k.starts_with("mcp_") { return Err("Les réglages MCP ne se changent que dans Paramètres, sur le PC.".into()); }
            super::set_option(app.state::<AppState>(), k, a.get("value").cloned().unwrap_or(Value::Null))?;
            Ok(json!({"ok": true}))
        }
        "list_commands" => {
            let f = so(a, "filter").unwrap_or_default().to_lowercase();
            let all: Value = serde_json::from_str(COMMANDS_JSON).unwrap_or(json!([]));
            let v: Vec<Value> = all.as_array().cloned().unwrap_or_default().into_iter().filter(|c| c["cmd"].as_str().map(|n| n.contains(&f)).unwrap_or(false)).collect();
            Ok(json!({"note": "Arguments en camelCase pour invoke_command (ex. new_name → newName).", "commands": v}))
        }
        "invoke_command" => {
            let cmd = s(a, "command")?;
            if cmd.starts_with("mcp_") { return Err("Commande réservée.".into()); }
            let all: Value = serde_json::from_str(COMMANDS_JSON).unwrap_or(json!([]));
            if !all.as_array().map(|l| l.iter().any(|c| c["cmd"] == cmd.as_str())).unwrap_or(false) { return Err(format!("Commande inconnue : {cmd} (voir list_commands).")); }
            if ["delete", "remove", "logout", "restore", "update_install"].iter().any(|w| cmd.contains(w)) { confirmed(a)?; }
            let args = a.get("args").cloned().unwrap_or(json!({}));
            if cmd == "set_option" && args.get("key").and_then(Value::as_str).map(|k| k.starts_with("mcp_")).unwrap_or(false) { return Err("Les réglages MCP ne se changent que sur le PC.".into()); }
            ui_invoke(app, &cmd, args).await.map(redact)
        }
        _ => Err(format!("Outil inconnu : {name}")),
    }
}