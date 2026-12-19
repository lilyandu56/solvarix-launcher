//! Accès depuis Internet (sans Wi-Fi) : tunnel Cloudflare « quick tunnel ».
//! Le launcher télécharge `cloudflared` (programme officiel de Cloudflare) une seule fois, puis ouvre un tunnel vers le serveur MCP local.
//! L'adresse https://….trycloudflare.com est aléatoire, change à chaque ouverture, et le jeton reste obligatoire.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, BufReader};

use super::Res;

struct Tunnel { child: tokio::process::Child, url: String }
fn slot() -> &'static Mutex<Option<Tunnel>> { static S: OnceLock<Mutex<Option<Tunnel>>> = OnceLock::new(); S.get_or_init(Default::default) }
fn err_slot() -> &'static Mutex<String> { static E: OnceLock<Mutex<String>> = OnceLock::new(); E.get_or_init(Default::default) }

fn ready_flag() -> &'static AtomicBool { static R: AtomicBool = AtomicBool::new(false); &R }
/// Vrai quand l'adresse publique répond réellement (le DNS de Cloudflare peut mettre un moment, ou être bloqué sur certains réseaux).
pub fn ready() -> bool { ready_flag().load(Ordering::Relaxed) }
pub fn url() -> Option<String> { slot().lock().unwrap().as_ref().map(|t| t.url.clone()) }
pub fn last_error() -> String { err_slot().lock().unwrap().clone() }
pub fn stop() {
    ready_flag().store(false, Ordering::Relaxed);
    if let Some(mut t) = slot().lock().unwrap().take() { let _ = t.child.start_kill(); }
}

fn asset() -> Option<(&'static str, &'static str)> {
    if cfg!(all(windows, target_arch = "x86_64")) { Some(("cloudflared-windows-amd64.exe", "cloudflared.exe")) }
    else if cfg!(all(target_os = "linux", target_arch = "x86_64")) { Some(("cloudflared-linux-amd64", "cloudflared")) }
    else if cfg!(all(target_os = "linux", target_arch = "aarch64")) { Some(("cloudflared-linux-arm64", "cloudflared")) }
    else { None }
}

async fn ensure_binary() -> Res<std::path::PathBuf> {
    let (remote, local) = asset().ok_or("Le tunnel Internet n'est pas disponible sur ce système : utilise Tailscale (voir le tutoriel).")?;
    let dir = super::config::root().join("tools");
    let path = dir.join(local);
    if path.exists() { return Ok(path); }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let url = format!("https://github.com/cloudflare/cloudflared/releases/latest/download/{remote}");
    let bytes = super::net::client().get(&url).send().await.and_then(|r| r.error_for_status()).map_err(|e| format!("Téléchargement de cloudflared impossible : {e}"))?
        .bytes().await.map_err(|e| e.to_string())?;
    if bytes.len() < 1_000_000 { return Err("Fichier cloudflared incomplet.".into()); }
    let tmp = dir.join(format!("{local}.part"));
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)); }
    Ok(path)
}

/// Ouvre le tunnel vers le port local et retourne l'adresse publique.
pub async fn start(port: u16) -> Res<String> {
    stop();
    err_slot().lock().unwrap().clear();
    let r = start_inner(port).await;
    if let Err(e) = &r { *err_slot().lock().unwrap() = e.clone(); }
    r
}

async fn start_inner(port: u16) -> Res<String> {
    let bin = ensure_binary().await?;
    let mut cmd = tokio::process::Command::new(bin);
    cmd.args(["tunnel", "--no-autoupdate", "--protocol", "http2", "--url", &format!("http://127.0.0.1:{port}")])
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = cmd.spawn().map_err(|e| format!("Lancement de cloudflared impossible : {e}"))?;
    let stderr = child.stderr.take().ok_or("Pas de sortie de cloudflared")?;
    let (tx, rx) = tokio::sync::oneshot::channel::<String>();
    tokio::spawn(async move {
        let mut tx = Some(tx);
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(t) = tx.take() {
                if let Some(u) = find_url(&line) { let _ = t.send(u); } else { tx = Some(t); }
            }
        }
    });
    let url = match tokio::time::timeout(Duration::from_secs(40), rx).await {
        Ok(Ok(u)) => u,
        _ => { let _ = child.start_kill(); return Err("Le tunnel n'a pas démarré (pas d'Internet, ou Cloudflare bloqué sur ce réseau).".into()); }
    };
    *slot().lock().unwrap() = Some(Tunnel { child, url: url.clone() });
    ready_flag().store(false, Ordering::Relaxed);
    let probe = url.clone();
    tokio::spawn(async move {
        for _ in 0..75 { // jusqu'à ~2,5 minutes
            let ok = super::net::client().get(format!("{probe}/")).timeout(Duration::from_secs(5)).send().await.map(|r| r.status().is_success()).unwrap_or(false);
            if ok { ready_flag().store(true, Ordering::Relaxed); return; }
            if super::tunnel::url().as_deref() != Some(probe.as_str()) { return; } // tunnel arrêté ou remplacé
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        *err_slot().lock().unwrap() = "L'adresse Internet ne répond pas depuis ce réseau (DNS de Cloudflare). Réessaie plus tard ou utilise Tailscale (voir le tutoriel).".into();
    });
    Ok(url)
}

fn find_url(line: &str) -> Option<String> {
    let i = line.find("https://")?;
    let rest = &line[i..];
    let end = rest.find(|c: char| c.is_whitespace() || c == '|').unwrap_or(rest.len());
    let u = &rest[..end];
    (u.contains(".trycloudflare.com") && !u.contains("api.trycloudflare")).then(|| u.to_string())
}

pub fn info() -> Value { json!({"url": url(), "error": last_error()}) }