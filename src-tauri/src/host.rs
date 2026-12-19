//! Héberger un serveur Minecraft depuis le PC : création (Vanilla / Paper / Fabric), Java automatique (runtimes de Mojang),
//! démarrage / arrêt, console avec envoi de commandes, joueurs connectés, ouverture du port (UPnP), pare-feu Windows,
//! adresse à partager, sauvegarde du monde. Mêmes clés de config.json que la version Python (`hosts`, `last_host`) et même
//! dossier (Solvarix/servers/<nom>).
//! Les actions qui touchent au système (UPnP, pare-feu) ne partent que d'un clic de l'utilisateur sur leur bouton.
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, Once};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::config::{self, Config};
use crate::net::{self, client, download_all, Dl, Reporter};
use crate::{err, install, AppState, Res};

const LOG_MAX: usize = 3000;

pub fn parse_props(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('=').map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned())))
        .collect()
}

/// Remplace les clés existantes à leur place, ajoute les nouvelles à la fin ; commentaires et autres clés conservés
pub fn update_props(text: &str, upd: &[(String, String)]) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut seen = Vec::new();
    for l in lines.iter_mut() {
        if l.trim_start().starts_with('#') {
            continue;
        }
        if let Some((k, _)) = l.split_once('=') {
            let k = k.trim().to_owned();
            if let Some((_, v)) = upd.iter().find(|(x, _)| *x == k) {
                *l = format!("{k}={v}");
                seen.push(k);
            }
        }
    }
    for (k, v) in upd {
        if !seen.contains(k) {
            lines.push(format!("{k}={v}"));
        }
    }
    lines.join("\n") + "\n"
}

pub(crate) fn read_props(dir: &Path) -> BTreeMap<String, String> {
    parse_props(&std::fs::read_to_string(dir.join("server.properties")).unwrap_or_default())
}

fn write_props(dir: &Path, upd: &[(String, String)]) -> Result<()> {
    let p = dir.join("server.properties");
    let old = std::fs::read_to_string(&p).unwrap_or_default();
    std::fs::write(p, update_props(&old, upd))?;
    Ok(())
}

pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' && it.peek() == Some(&'[') {
            it.next();
            while let Some(&n) = it.peek() {
                it.next();
                if n.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// « Done (3.21s)! » : le serveur est prêt
pub fn is_ready(line: &str) -> bool {
    line.match_indices("Done (").any(|(i, _)| {
        let rest = &line[i + 6..];
        let n = rest.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(rest.len());
        n > 0 && rest[n..].starts_with("s)!")
    })
}

/// « ]: Pseudo joined the game » -> (Pseudo, true) ; « left the game » -> false
pub fn player_event(line: &str) -> Option<(String, bool)> {
    for (pat, joined) in [(" joined the game", true), (" left the game", false)] {
        if let Some(end) = line.find(pat) {
            let start = line[..end].rfind("]: ")? + 3;
            let name = &line[start..end];
            if (2..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Some((name.to_owned(), joined));
            }
        }
    }
    None
}

fn bind_failed(line: &str) -> bool {
    line.contains("FAILED TO BIND") || line.contains("Address already in use") || line.contains("Failed to bind to port")
}

/// Nom de dossier d'un serveur (même règle que la version Python)
pub fn slug(name: &str) -> String {
    let s: String = name.chars().filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' ')).collect();
    s.trim().replace(' ', "_")
}

/// Adresse privée ou partagée (CGNAT 100.64/10) : inutilisable depuis Internet
pub fn is_private(ip: &str) -> bool {
    let p: Vec<u8> = ip.split('.').filter_map(|x| x.parse().ok()).collect();
    if p.len() != 4 {
        return false;
    }
    p[0] == 10 || (p[0] == 192 && p[1] == 168) || (p[0] == 172 && (16..=31).contains(&p[1])) || (p[0] == 100 && (64..=127).contains(&p[1]))
}

pub fn local_ip() -> String {
    // aucune donnée n'est envoyée : connect() sur UDP choisit juste l'interface de sortie
    std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| { s.connect("8.8.8.8:80")?; s.local_addr() })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".into())
}

static PUBLIC_IP: Mutex<Option<(String, Instant)>> = Mutex::new(None);

async fn public_ip() -> String {
    let cached = PUBLIC_IP.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some((ip, t)) = cached {
        if t.elapsed() < Duration::from_secs(600) {
            return ip;
        }
    }
    let ip = match client().get("https://api.ipify.org").timeout(Duration::from_secs(6)).send().await {
        Ok(r) => r.text().await.unwrap_or_default().trim().to_owned(),
        Err(_) => String::new(),
    };
    let ok = ip.parse::<std::net::IpAddr>().is_ok();
    let ip = if ok { ip } else { String::new() };
    *PUBLIC_IP.lock().unwrap_or_else(|e| e.into_inner()) = Some((ip.clone(), Instant::now()));
    ip
}

/// En-tête LOCATION d'une réponse SSDP
pub fn ssdp_location(resp: &str) -> Option<String> {
    resp.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        (k.trim().eq_ignore_ascii_case("location")).then(|| v.trim().to_owned()).filter(|v| v.starts_with("http"))
    })
}

fn tag<'a>(s: &'a str, t: &str) -> Option<&'a str> {
    let a = s.find(&format!("<{t}>"))? + t.len() + 2;
    let b = s[a..].find(&format!("</{t}>"))? + a;
    Some(s[a..b].trim())
}

/// (URL de contrôle, type de service) du service WANIPConnection / WANPPPConnection dans la description de la box
pub fn wan_service(xml: &str, location: &str) -> Option<(String, String)> {
    let base = reqwest::Url::parse(location).ok()?;
    xml.split("<service>").skip(1).find_map(|blk| {
        let blk = blk.split("</service>").next()?;
        let st = tag(blk, "serviceType")?;
        let wan = ["urn:schemas-upnp-org:service:WANIPConnection:", "urn:schemas-upnp-org:service:WANPPPConnection:"].iter().any(|p| st.starts_with(p));
        if !wan {
            return None;
        }
        let ctrl = base.join(tag(blk, "controlURL")?).ok()?;
        Some((ctrl.to_string(), st.to_owned()))
    })
}

pub fn soap_envelope(action: &str, st: &str, args: &[(&str, String)]) -> String {
    let body: String = args.iter().map(|(k, v)| format!("<{k}>{v}</{k}>")).collect();
    format!("<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
             s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"{st}\">{body}</u:{action}></s:Body></s:Envelope>")
}

fn ssdp_discover() -> Result<String> {
    let msg = "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\n\r\n";
    let s = std::net::UdpSocket::bind("0.0.0.0:0")?;
    s.set_read_timeout(Some(Duration::from_millis(1200)))?;
    for _ in 0..2 {
        s.send_to(msg.as_bytes(), "239.255.255.250:1900")?;
    }
    let end = Instant::now() + Duration::from_millis(3500);
    let mut buf = [0u8; 4096];
    while Instant::now() < end {
        if let Ok((n, _)) = s.recv_from(&mut buf) {
            if let Some(l) = ssdp_location(&String::from_utf8_lossy(&buf[..n])) {
                return Ok(l);
            }
        }
    }
    bail!("Aucune box compatible UPnP trouvée.")
}

#[derive(Clone)]
struct Upnp {
    ctrl: String,
    st: String,
    port: u16,
}

async fn soap(ctrl: &str, st: &str, action: &str, args: &[(&str, String)]) -> Result<String> {
    let r = client().post(ctrl).timeout(Duration::from_secs(6))
        .header("Content-Type", "text/xml; charset=\"utf-8\"")
        .header("SOAPAction", format!("\"{st}#{action}\""))
        .body(soap_envelope(action, st, args))
        .send().await?;
    if !r.status().is_success() {
        bail!("UPnP {action} : HTTP {}", r.status().as_u16());
    }
    Ok(r.text().await?)
}

async fn upnp_open(port: u16, ip: &str) -> Result<(Upnp, String)> {
    let loc = tokio::task::spawn_blocking(ssdp_discover).await??;
    let xml = client().get(&loc).timeout(Duration::from_secs(5)).send().await?.text().await?;
    let (ctrl, st) = wan_service(&xml, &loc).ok_or_else(|| anyhow!("Service UPnP introuvable sur la box."))?;
    let mut last = anyhow!("UPnP indisponible");
    for lease in [0, 86400] {
        let args = [("NewRemoteHost", String::new()), ("NewExternalPort", port.to_string()), ("NewProtocol", "TCP".into()),
                    ("NewInternalPort", port.to_string()), ("NewInternalClient", ip.to_owned()), ("NewEnabled", "1".into()),
                    ("NewPortMappingDescription", "Solvarix Minecraft".into()), ("NewLeaseDuration", lease.to_string())];
        match soap(&ctrl, &st, "AddPortMapping", &args).await {
            Ok(_) => {
                let ext = soap(&ctrl, &st, "GetExternalIPAddress", &[]).await.ok()
                    .and_then(|x| tag(&x, "NewExternalIPAddress").map(str::to_owned)).unwrap_or_default();
                return Ok((Upnp { ctrl, st, port }, ext));
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

async fn upnp_close(u: Upnp) {
    let args = [("NewRemoteHost", String::new()), ("NewExternalPort", u.port.to_string()), ("NewProtocol", "TCP".into())];
    let _ = soap(&u.ctrl, &u.st, "DeletePortMapping", &args).await;
}

struct Proc {
    child: Arc<Mutex<Child>>,
    stdin: Option<ChildStdin>,
}

#[derive(Default)]
struct Host {
    id: String,
    state: &'static str,
    proc: Option<Proc>,
    players: Vec<String>,
    t_up: i64,
    log: VecDeque<String>,
    stop_asked: bool,
    bind_fail: bool,
    kill_at: Option<Instant>,
    upnp: Option<Upnp>,
}

static H: LazyLock<Mutex<Host>> = LazyLock::new(|| Mutex::new(Host { state: "stopped", ..Default::default() }));

fn h() -> MutexGuard<'static, Host> {
    H.lock().unwrap_or_else(|e| e.into_inner())
}

fn status_of(x: &Host) -> Value {
    json!({"id": x.id, "state": x.state, "players": x.players, "t_up": x.t_up, "upnp": x.upnp.is_some()})
}

fn emit_status(app: &AppHandle) {
    let s = status_of(&h());
    let _ = app.emit("host", s);
}

fn note(app: &AppHandle, msg: &str, kind: &str) {
    let _ = app.emit("host-note", json!({"msg": msg, "kind": kind}));
}

fn push_log(app: &AppHandle, line: String) {
    let id = {
        let mut x = h();
        x.log.push_back(line.clone());
        while x.log.len() > LOG_MAX {
            x.log.pop_front();
        }
        x.id.clone()
    };
    let _ = app.emit("host-log", json!({"id": id, "line": line}));
}

fn handle_line(app: &AppHandle, raw: &str) {
    let line = strip_ansi(raw).trim_end().to_owned();
    if line.is_empty() {
        return;
    }
    push_log(app, line.clone());
    let mut changed = false;
    if is_ready(&line) {
        let mut x = h();
        if x.state == "starting" {
            x.state = "online";
            x.t_up = chrono::Utc::now().timestamp();
            changed = true;
            drop(x);
            note(app, "Serveur prêt ! Tes amis peuvent se connecter.", "ok");
        }
    }
    if let Some((n, joined)) = player_event(&line) {
        let mut x = h();
        if joined && !x.players.contains(&n) {
            x.players.push(n.clone());
            drop(x);
            note(app, &format!("{n} a rejoint le serveur"), "info");
        } else if !joined {
            x.players.retain(|p| *p != n);
        }
        changed = true;
    }
    if bind_failed(&line) {
        h().bind_fail = true;
    }
    if changed {
        emit_status(app);
    }
}

fn on_exit(app: &AppHandle, code: Option<i32>) {
    let (upnp, bind_fail, asked) = {
        let mut x = h();
        x.proc = None;
        x.state = "stopped";
        x.players.clear();
        x.t_up = 0;
        x.kill_at = None;
        (x.upnp.take(), x.bind_fail, x.stop_asked)
    };
    if let Some(u) = upnp {
        tauri::async_runtime::spawn(upnp_close(u));
    }
    let code_s = code.map(|c| c.to_string()).unwrap_or_else(|| "?".into());
    push_log(app, format!("Serveur arrêté (code {code_s})."));
    if bind_fail {
        note(app, "Le port est déjà utilisé : change-le dans les réglages ou ferme l'autre serveur.", "err");
    } else if !asked && code != Some(0) {
        note(app, &format!("Le serveur s'est arrêté de façon inattendue (code {code_s}). Regarde la console."), "err");
    } else if asked {
        note(app, "Serveur arrêté proprement.", "ok");
    }
    emit_status(app);
}

fn write_stdin(line: &str) -> bool {
    let mut x = h();
    let Some(p) = x.proc.as_mut() else { return false };
    let Some(si) = p.stdin.as_mut() else { return false };
    si.write_all(format!("{line}\n").as_bytes()).and_then(|_| si.flush()).is_ok()
}

fn running_id() -> Option<String> {
    let x = h();
    x.proc.as_ref().map(|_| x.id.clone())
}

/// Arrêt propre à la fermeture du launcher (fenêtre principale) : « stop », 25 s maximum, puis arrêt forcé ; port UPnP refermé.
fn shutdown_blocking() {
    let child = {
        let mut x = h();
        x.stop_asked = true;
        x.proc.as_ref().map(|p| p.child.clone())
    };
    if let Some(c) = child {
        write_stdin("stop");
        let end = Instant::now() + Duration::from_secs(25);
        loop {
            let done = c.lock().unwrap_or_else(|e| e.into_inner()).try_wait().map(|s| s.is_some()).unwrap_or(true);
            if done {
                break;
            }
            if Instant::now() > end {
                let _ = c.lock().unwrap_or_else(|e| e.into_inner()).kill();
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    if let Some(u) = h().upnp.take() {
        // thread à part : jamais de block_on dans un contexte tokio
        let _ = std::thread::spawn(move || tauri::async_runtime::block_on(upnp_close(u))).join();
    }
}

static CLOSE_HOOK: Once = Once::new();

fn install_close_hook(app: &AppHandle) {
    CLOSE_HOOK.call_once(|| {
        if let Some(w) = app.get_webview_window("main") {
            w.on_window_event(|e| {
                if matches!(e, tauri::WindowEvent::CloseRequested { .. }) {
                    shutdown_blocking();
                }
            });
        }
    });
}

fn hosts(c: &Config) -> Vec<Value> {
    c.extra.get("hosts").and_then(Value::as_array).cloned().unwrap_or_default()
}

fn host_of(c: &Config, id: &str) -> Res<Value> {
    hosts(c).into_iter().find(|h| h["id"] == id).ok_or_else(|| "Serveur introuvable.".to_string())
}

fn dir_of(h: &Value) -> PathBuf {
    PathBuf::from(h["dir"].as_str().unwrap_or(""))
}

fn port_of(h: &Value) -> u16 {
    read_props(&dir_of(h)).get("server-port").and_then(|p| p.parse().ok())
        .or_else(|| h["port"].as_u64().map(|p| p as u16)).unwrap_or(25565)
}

fn servers_root() -> PathBuf {
    config::root().join("servers")
}

const MANIFEST: &str = install::MANIFEST;

async fn paper_url(mc: &str) -> Result<String> {
    // API « Fill » (v3), puis l'ancienne API v2 si besoin
    if let Ok(bl) = net::get_json::<Value>(&format!("https://fill.papermc.io/v3/projects/paper/versions/{mc}/builds")).await {
        let list = bl.as_array().cloned().unwrap_or_default();
        let stable = |b: &&Value| matches!(b["channel"].as_str(), Some("STABLE" | "RECOMMENDED"));
        let best = list.iter().filter(stable).max_by_key(|b| b["id"].as_i64()).or_else(|| list.iter().max_by_key(|b| b["id"].as_i64()));
        if let Some(u) = best.and_then(|b| b["downloads"]["server:default"]["url"].as_str()) {
            return Ok(u.to_owned());
        }
    }
    let r: Value = net::get_json(&format!("https://api.papermc.io/v2/projects/paper/versions/{mc}/builds")).await
        .map_err(|_| anyhow!("Paper n'est pas disponible pour cette version."))?;
    let bl = r["builds"].as_array().filter(|b| !b.is_empty()).ok_or_else(|| anyhow!("Paper n'est pas disponible pour cette version."))?;
    let b = bl.iter().rev().find(|x| x["channel"] == "default").unwrap_or(&bl[bl.len() - 1]);
    Ok(format!("https://api.papermc.io/v2/projects/paper/versions/{mc}/builds/{}/downloads/{}",
               b["build"].as_i64().unwrap_or(0), b["downloads"]["application"]["name"].as_str().unwrap_or("")))
}

async fn fabric_url(mc: &str) -> Result<String> {
    let lv: Value = net::get_json(&format!("https://meta.fabricmc.net/v2/versions/loader/{mc}")).await?;
    let lv = lv.as_array().filter(|l| !l.is_empty()).ok_or_else(|| anyhow!("Fabric n'est pas disponible pour cette version."))?;
    let loader = lv.iter().find(|x| x["loader"]["stable"].as_bool() == Some(true)).unwrap_or(&lv[0])["loader"]["version"].as_str().unwrap_or("").to_owned();
    let iv: Value = net::get_json("https://meta.fabricmc.net/v2/versions/installer").await?;
    let iv = iv.as_array().filter(|l| !l.is_empty()).ok_or_else(|| anyhow!("installeur Fabric introuvable"))?;
    let inst = iv.iter().find(|x| x["stable"].as_bool() == Some(true)).unwrap_or(&iv[0])["version"].as_str().unwrap_or("").to_owned();
    Ok(format!("https://meta.fabricmc.net/v2/versions/loader/{mc}/{loader}/{inst}/server/jar"))
}

/// Télécharge server.jar et Java ; retourne le composant Java (javaVersion.component)
async fn install_server(dir: &Path, typ: &str, mc: &str, rep: &Reporter) -> Result<String> {
    std::fs::create_dir_all(dir)?;
    let man: Value = net::get_json(MANIFEST).await?;
    let ent = man["versions"].as_array().and_then(|v| v.iter().find(|e| e["id"] == mc)).ok_or_else(|| anyhow!("Version inconnue : {mc}"))?;
    let vj: Value = net::get_json(ent["url"].as_str().unwrap_or("")).await?;
    let comp = vj.pointer("/javaVersion/component").and_then(Value::as_str).unwrap_or("jre-legacy").to_owned();
    let (url, sha1) = match typ {
        "paper" => (paper_url(mc).await?, None),
        "fabric" => (fabric_url(mc).await?, None),
        _ => {
            let sv = vj.pointer("/downloads/server").ok_or_else(|| anyhow!("Pas de serveur officiel pour cette version."))?;
            (sv["url"].as_str().unwrap_or("").to_owned(), sv["sha1"].as_str().map(str::to_owned))
        }
    };
    rep.status(&format!("Téléchargement du serveur ({typ} {mc})..."));
    download_all(vec![Dl::new(url, dir.join("server.jar"), sha1, None)], rep, "Serveur").await?;
    install::ensure_java(&config::mc_dir(), &vj, rep).await?;
    std::fs::write(dir.join("eula.txt"), "# Accepte via Solvarix (https://aka.ms/MinecraftEULA)\neula=true\n")?;
    Ok(comp)
}

const GAMEMODES: &[&str] = &["survival", "creative", "adventure", "spectator"];
const DIFFS: &[&str] = &["peaceful", "easy", "normal", "hard"];

/// Réglages venant de l'interface -> lignes de server.properties (valeurs contrôlées)
fn props_from(o: &Value) -> Vec<(String, String)> {
    let b = |k: &str, d: bool| o[k].as_bool().unwrap_or(d).to_string();
    let pick = |k: &str, list: &[&str], d: &str| o[k].as_str().filter(|v| list.contains(v)).unwrap_or(d).to_owned();
    let motd: String = o["motd"].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(120).collect();
    let wl = b("whitelist", false);
    vec![
        ("server-port".into(), o["port"].as_u64().unwrap_or(25565).clamp(1024, 65535).to_string()),
        ("max-players".into(), o["max_players"].as_u64().unwrap_or(10).clamp(1, 200).to_string()),
        ("gamemode".into(), pick("gamemode", GAMEMODES, "survival")),
        ("difficulty".into(), pick("difficulty", DIFFS, "normal")),
        ("motd".into(), if motd.trim().is_empty() { "Serveur Solvarix".into() } else { motd.trim().to_owned() }),
        ("online-mode".into(), b("online", true)),
        ("pvp".into(), b("pvp", true)),
        ("white-list".into(), wl.clone()),
        ("enforce-whitelist".into(), wl),
    ]
}

/// Versions « release » proposées à la création (60 dernières)
#[tauri::command]
pub(crate) async fn host_versions() -> Res<Vec<String>> {
    let m: Value = net::get_json(MANIFEST).await.map_err(err)?;
    Ok(m["versions"].as_array().into_iter().flatten().filter(|v| v["type"] == "release")
        .filter_map(|v| v["id"].as_str().map(str::to_owned)).take(60).collect())
}

/// Serveurs créés + état du processus (et sa console, pour réafficher la page)
#[tauri::command]
pub(crate) fn host_list(state: State<AppState>) -> Value {
    let c = state.cfg();
    let list: Vec<Value> = hosts(&c).into_iter().map(|mut h| {
        let p = read_props(&dir_of(&h));
        h["props"] = json!(p);
        h["ok"] = json!(dir_of(&h).join("server.jar").is_file());
        h
    }).collect();
    let x = h();
    json!({"hosts": list, "last": c.extra.get("last_host").cloned().unwrap_or(Value::Null), "status": status_of(&x), "log": x.log})
}

#[tauri::command]
pub(crate) fn host_select(state: State<AppState>, id: String) -> Res<()> {
    state.edit(|c| { c.extra.insert("last_host".into(), json!(id)); })
}

/// Crée un serveur : télécharge server.jar (Vanilla / Paper / Fabric) et Java, accepte l'EULA, écrit server.properties
#[tauri::command]
pub(crate) async fn host_create(app: AppHandle, state: State<'_, AppState>, opts: Value) -> Res<Value> {
    let name = opts["name"].as_str().unwrap_or("").trim().to_owned();
    let sl = slug(&name);
    if sl.is_empty() {
        return Err("Donne un nom au serveur.".into());
    }
    let mc = opts["mc"].as_str().unwrap_or("").to_owned();
    if mc.is_empty() || !mc.chars().all(|c| c.is_ascii_alphanumeric() || ".-_ ".contains(c)) {
        return Err("Choisis une version.".into());
    }
    if opts["eula"].as_bool() != Some(true) {
        return Err("Tu dois accepter l'EULA de Minecraft pour héberger un serveur.".into());
    }
    let typ = match opts["type"].as_str() { Some(t @ ("paper" | "fabric")) => t, _ => "vanilla" }.to_owned();
    let dir = servers_root().join(&sl);
    if dir.exists() {
        return Err("Un serveur porte déjà ce nom.".into());
    }
    let total = config::total_ram_mb();
    let cap = (total * 3 / 4 / 512 * 512).max(2048);
    let ram = opts["ram"].as_u64().unwrap_or(2048).clamp(1024, cap);
    let props = props_from(&opts);
    let port: u16 = props[0].1.parse().unwrap_or(25565);
    let rep = Reporter::new(app);
    let res = async {
        let comp = install_server(&dir, &typ, &mc, &rep).await?;
        write_props(&dir, &props)?;
        Ok::<_, anyhow::Error>(comp)
    }.await;
    rep.progress("", 0, 0);
    let comp = match res {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(format!("Échec : {}", e.to_string().chars().take(200).collect::<String>()));
        }
    };
    let id = uuid::Uuid::new_v4().simple().to_string()[..8].to_owned();
    let host = json!({"id": id, "name": name, "type": typ, "mc": mc, "ram": ram, "port": port, "dir": dir.display().to_string(),
                      "java_comp": comp, "eula": true});
    state.edit(|c| {
        let mut l = hosts(c);
        l.push(host.clone());
        c.extra.insert("hosts".into(), json!(l));
        c.extra.insert("last_host".into(), json!(id));
    })?;
    Ok(host)
}

/// Réglages (server.properties + RAM). Refusé pendant que ce serveur tourne.
#[tauri::command]
pub(crate) fn host_settings(state: State<AppState>, id: String, opts: Value) -> Res<()> {
    if running_id().as_deref() == Some(id.as_str()) {
        return Err("Arrête le serveur avant de changer ses réglages.".into());
    }
    let hst = host_of(&state.cfg(), &id)?;
    let props = props_from(&opts);
    write_props(&dir_of(&hst), &props).map_err(err)?;
    let cap = (config::total_ram_mb() * 3 / 4 / 512 * 512).max(2048);
    let ram = opts["ram"].as_u64().unwrap_or(2048).clamp(1024, cap);
    let port: u16 = props[0].1.parse().unwrap_or(25565);
    state.edit(|c| {
        let mut l = hosts(c);
        for x in l.iter_mut().filter(|x| x["id"] == id.as_str()) {
            x["ram"] = json!(ram);
            x["port"] = json!(port);
        }
        c.extra.insert("hosts".into(), json!(l));
    })
}

/// Réglages actuels (server.properties + RAM + port) pour préremplir le panneau « Réglages du serveur ».
#[tauri::command]
pub(crate) fn host_props(state: State<AppState>, id: String) -> Res<Value> {
    let hst = host_of(&state.cfg(), &id)?;
    Ok(json!({"props": read_props(&dir_of(&hst)), "ram": hst["ram"], "port": hst["port"]}))
}

/// Supprime le serveur et ses fichiers (l'interface demande confirmation). Seuls les dossiers sous Solvarix/servers sont effacés.
#[tauri::command]
pub(crate) fn host_delete(state: State<AppState>, id: String) -> Res<()> {
    if running_id().as_deref() == Some(id.as_str()) {
        return Err("Arrête le serveur avant de le supprimer.".into());
    }
    let hst = host_of(&state.cfg(), &id)?;
    let d = dir_of(&hst);
    let root = servers_root();
    if d.starts_with(&root) && d != root && !d.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        let _ = std::fs::remove_dir_all(&d);
    }
    state.edit(|c| {
        let mut l = hosts(c);
        l.retain(|x| x["id"] != id.as_str());
        c.extra.insert("hosts".into(), json!(l));
    })
}

#[tauri::command]
pub(crate) fn host_open_dir(state: State<AppState>, id: String) -> Res<()> {
    let d = dir_of(&host_of(&state.cfg(), &id)?);
    open::that_detached(d).map_err(err)
}

/// Démarre le serveur (Java de Mojang installé au besoin). La sortie arrive par les événements `host-log`, l'état par `host`.
#[tauri::command]
pub(crate) async fn host_start(app: AppHandle, state: State<'_, AppState>, id: String) -> Res<()> {
    let hst = host_of(&state.cfg(), &id)?;
    let dir = dir_of(&hst);
    if !dir.join("server.jar").is_file() {
        return Err("Fichiers du serveur introuvables. Supprime-le puis recrée-le.".into());
    }
    {
        let mut x = h();
        if x.state != "stopped" {
            return Err("Un serveur est déjà en marche.".into());
        }
        let upnp = x.upnp.take(); // port déjà ouvert à la main avant le démarrage : gardé
        *x = Host { id: id.clone(), state: "starting", upnp, ..Default::default() };
    }
    install_close_hook(&app);
    emit_status(&app);
    push_log(&app, "Préparation de Java...".into());
    let comp = hst["java_comp"].as_str().filter(|s| !s.is_empty()).unwrap_or("jre-legacy").to_owned();
    let rep = Reporter::new(app.clone());
    let java = match install::ensure_java(&config::mc_dir(), &json!({"javaVersion": {"component": comp}}), &rep).await {
        Ok(j) => j,
        Err(e) => {
            h().state = "stopped";
            emit_status(&app);
            return Err(format!("Java indisponible : {}", e.to_string().chars().take(120).collect::<String>()));
        }
    };
    let _ = std::fs::write(dir.join("eula.txt"), "eula=true\n");
    let ram = hst["ram"].as_u64().unwrap_or(2048).max(512);
    let args = vec![format!("-Xmx{ram}M"), format!("-Xms{}M", ram.min(1024)), "-jar".into(), "server.jar".into(), "nogui".into()];
    push_log(&app, format!("> java {}", args.join(" ")));
    let mut c = Command::new(&java);
    c.args(&args).current_dir(&dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = match c.spawn() {
        Ok(ch) => ch,
        Err(e) => {
            h().state = "stopped";
            push_log(&app, "Impossible de démarrer le serveur.".into());
            emit_status(&app);
            return Err(format!("Impossible de démarrer le serveur : {e}"));
        }
    };
    let (out, errp, stdin) = (child.stdout.take(), child.stderr.take(), child.stdin.take());
    let child = Arc::new(Mutex::new(child));
    h().proc = Some(Proc { child: child.clone(), stdin });
    let readers: Vec<std::thread::JoinHandle<()>> = [out.map(|o| Box::new(o) as Box<dyn std::io::Read + Send>), errp.map(|e| Box::new(e) as _)]
        .into_iter().flatten().map(|r| {
            let app = app.clone();
            std::thread::spawn(move || {
                let mut rd = BufReader::new(r);
                let mut buf = Vec::new();
                while rd.read_until(b'\n', &mut buf).map(|n| n > 0).unwrap_or(false) {
                    handle_line(&app, &String::from_utf8_lossy(&buf));
                    buf.clear();
                }
            })
        }).collect();
    // surveillance : fin du processus, arrêt forcé 40 s après « stop » si le serveur ne répond plus
    std::thread::spawn(move || {
        let code = loop {
            std::thread::sleep(Duration::from_millis(250));
            // ordre des verrous : jamais H pendant que le processus est verrouillé
            let overdue = h().kill_at.is_some_and(|t| Instant::now() > t);
            let mut ch = child.lock().unwrap_or_else(|e| e.into_inner());
            match ch.try_wait() {
                Ok(Some(s)) => break s.code(),
                Ok(None) => {}
                Err(_) => break None,
            }
            if overdue {
                let _ = ch.kill();
            }
        };
        for r in readers {
            let _ = r.join();
        }
        on_exit(&app, code);
    });
    Ok(())
}

#[tauri::command]
pub(crate) fn host_stop(app: AppHandle) -> Res<()> {
    {
        let mut x = h();
        if x.proc.is_none() {
            return Ok(());
        }
        x.stop_asked = true;
        x.state = "stopping";
        x.kill_at = Some(Instant::now() + Duration::from_secs(40));
    }
    if !write_stdin("stop") {
        // entrée fermée : arrêt forcé
        let child = h().proc.as_ref().map(|p| p.child.clone());
        if let Some(c) = child {
            let _ = c.lock().unwrap_or_else(|e| e.into_inner()).kill();
        }
    }
    emit_status(&app);
    Ok(())
}

/// Envoie une commande à la console du serveur (say, op, whitelist add…)
#[tauri::command]
pub(crate) fn host_cmd(app: AppHandle, text: String) -> Res<()> {
    let t: String = text.chars().filter(|c| !c.is_control()).collect();
    let t = t.trim();
    if t.is_empty() {
        return Ok(());
    }
    if !write_stdin(t) {
        return Err("Le serveur n'est pas démarré.".into());
    }
    push_log(&app, format!("> {t}"));
    Ok(())
}

/// Adresses à partager : réseau local et Internet (l'IP publique est gardée 10 min)
#[tauri::command]
pub(crate) async fn host_addr(state: State<'_, AppState>, id: String) -> Res<Value> {
    let port = port_of(&host_of(&state.cfg(), &id)?);
    let fmt = |ip: &str| if ip.is_empty() { String::new() } else if port == 25565 { ip.to_owned() } else { format!("{ip}:{port}") };
    let lan = tokio::task::spawn_blocking(local_ip).await.map_err(err)?;
    let pubip = public_ip().await;
    Ok(json!({"port": port, "lan": fmt(&lan), "pub": fmt(&pubip)}))
}

/// Ouvre le port sur la box (UPnP). Refermé à l'arrêt du serveur. Uniquement sur clic de l'utilisateur.
#[tauri::command]
pub(crate) async fn host_upnp(app: AppHandle, state: State<'_, AppState>, id: String) -> Res<Value> {
    let port = port_of(&host_of(&state.cfg(), &id)?);
    let ip = tokio::task::spawn_blocking(local_ip).await.map_err(err)?;
    let (u, ext) = upnp_open(port, &ip).await.map_err(|e| format!("UPnP indisponible : {}", e.to_string().chars().take(120).collect::<String>()))?;
    let old = h().upnp.replace(u);
    if let Some(old) = old {
        if old.port != port {
            upnp_close(old).await;
        }
    }
    emit_status(&app);
    Ok(json!({"port": port, "ext": ext, "cgnat": !ext.is_empty() && is_private(&ext)}))
}

/// Ajoute une règle entrante au pare-feu Windows (fenêtre administrateur de Windows). Uniquement sur clic de l'utilisateur.
#[tauri::command]
pub(crate) fn host_firewall(state: State<AppState>, id: String) -> Res<u16> {
    if !cfg!(windows) {
        return Err("Réservé à Windows.".into());
    }
    let port = port_of(&host_of(&state.cfg(), &id)?);
    let arg = format!("advfirewall firewall add rule name=\"Solvarix Minecraft {port}\" dir=in action=allow protocol=TCP localport={port}");
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-Command", &format!("Start-Process netsh -Verb RunAs -WindowStyle Hidden -ArgumentList '{arg}'")]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c.spawn().map_err(err)?;
    Ok(port)
}

fn zip_world(dir: &Path) -> Result<PathBuf> {
    let lvl = read_props(dir).get("level-name").cloned().filter(|s| !s.is_empty()).unwrap_or_else(|| "world".into());
    let worlds: Vec<PathBuf> = std::fs::read_dir(dir)?.flatten().map(|e| e.path())
        .filter(|p| p.is_dir() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&lvl)))
        .collect();
    if worlds.is_empty() {
        bail!("Aucun monde à sauvegarder pour l'instant.");
    }
    let out = dir.join("backups");
    std::fs::create_dir_all(&out)?;
    let z = out.join(format!("monde_{}.zip", chrono::Local::now().format("%Y%m%d_%H%M%S")));
    let mut w = zip::ZipWriter::new(std::fs::File::create(&z)?);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut stack = worlds;
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d)?.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.file_name().and_then(|n| n.to_str()) != Some("session.lock") {
                // fichier verrouillé ou en cours d'écriture : ignoré, comme dans la version Python
                if let Ok(data) = std::fs::read(&p) {
                    let rel = p.strip_prefix(dir)?.to_string_lossy().replace('\\', "/");
                    w.start_file(rel, opts)?;
                    w.write_all(&data)?;
                }
            }
        }
    }
    w.finish()?;
    Ok(z)
}

/// Sauvegarde du monde (zip dans le dossier backups du serveur). Serveur allumé : « save-all flush » d'abord.
#[tauri::command]
pub(crate) async fn host_backup(state: State<'_, AppState>, id: String) -> Res<String> {
    let dir = dir_of(&host_of(&state.cfg(), &id)?);
    if running_id().as_deref() == Some(id.as_str()) && write_stdin("save-all flush") {
        tokio::time::sleep(Duration::from_secs(4)).await;
    }
    let z = tokio::task::spawn_blocking(move || zip_world(&dir)).await.map_err(err)?.context("sauvegarde").map_err(|e| format!("{e:#}"))?;
    Ok(z.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn properties() {
        let txt = "#Minecraft server properties\nmotd=Old\nserver-port=25565\npvp=true\n";
        let p = parse_props(txt);
        assert_eq!(p.get("motd").map(String::as_str), Some("Old"));
        assert!(!p.contains_key("#Minecraft server properties"));
        let out = update_props(txt, &[("motd".into(), "Nouveau".into()), ("max-players".into(), "5".into())]);
        assert_eq!(out, "#Minecraft server properties\nmotd=Nouveau\nserver-port=25565\npvp=true\nmax-players=5\n");
        assert_eq!(update_props("", &[("a".into(), "1".into())]), "a=1\n");
        let pr = props_from(&json!({"port": 80, "max_players": 999, "gamemode": "hack", "difficulty": "hard", "motd": "a\nb", "whitelist": true}));
        let m: BTreeMap<_, _> = pr.into_iter().collect();
        assert_eq!(m["server-port"], "1024");
        assert_eq!(m["max-players"], "200");
        assert_eq!(m["gamemode"], "survival");
        assert_eq!(m["difficulty"], "hard");
        assert_eq!(m["motd"], "ab");
        assert_eq!(m["enforce-whitelist"], "true");
        assert_eq!(m["online-mode"], "true");
    }

    #[test]
    fn console_lines() {
        assert_eq!(strip_ansi("\x1b[32m[12:00:00 INFO]\x1b[0m: Hello"), "[12:00:00 INFO]: Hello");
        assert!(is_ready("[12:00:03] [Server thread/INFO]: Done (3.214s)! For help, type \"help\""));
        assert!(is_ready("[12:00:03 INFO]: Done (12,5s)! For help"));
        assert!(!is_ready("[12:00:03 INFO]: Done (s)!"));
        assert!(!is_ready("Done loading"));
        assert_eq!(player_event("[12:01:00] [Server thread/INFO]: Steve_42 joined the game"), Some(("Steve_42".into(), true)));
        assert_eq!(player_event("[12:01:00 INFO]: Alex left the game"), Some(("Alex".into(), false)));
        assert_eq!(player_event("[12:01:00 INFO]: <Bob> x joined the game"), None);
        assert!(bind_failed("**** FAILED TO BIND TO PORT!"));
    }

    #[test]
    fn names_and_ips() {
        assert_eq!(slug("  Survie entre amis! "), "Survie_entre_amis");
        assert_eq!(slug("../../x"), "x");
        assert_eq!(slug("Été"), "Été");
        assert!(is_private("192.168.1.10") && is_private("10.0.0.1") && is_private("172.20.0.1") && is_private("100.70.1.1"));
        assert!(!is_private("8.8.8.8") && !is_private("172.40.0.1") && !is_private("abc"));
    }

    #[test]
    fn upnp_parsing() {
        let r = "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=120\r\nLocation: http://192.168.1.1:5000/rootDesc.xml\r\nST: x\r\n\r\n";
        assert_eq!(ssdp_location(r).as_deref(), Some("http://192.168.1.1:5000/rootDesc.xml"));
        let xml = "<root><device><serviceList><service><serviceType>urn:schemas-upnp-org:service:Layer3Forwarding:1</serviceType>\
                   <controlURL>/x</controlURL></service><service><serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType>\
                   <controlURL>/ctl/IPConn</controlURL></service></serviceList></device></root>";
        assert_eq!(wan_service(xml, "http://192.168.1.1:5000/rootDesc.xml"),
                   Some(("http://192.168.1.1:5000/ctl/IPConn".into(), "urn:schemas-upnp-org:service:WANIPConnection:1".into())));
        let env = soap_envelope("GetExternalIPAddress", "urn:x:1", &[("A", "1".into())]);
        assert!(env.contains("<u:GetExternalIPAddress xmlns:u=\"urn:x:1\"><A>1</A></u:GetExternalIPAddress>"));
        assert_eq!(tag("<r><NewExternalIPAddress>1.2.3.4</NewExternalIPAddress></r>", "NewExternalIPAddress"), Some("1.2.3.4"));
    }
}
