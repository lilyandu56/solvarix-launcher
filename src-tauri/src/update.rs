//! Mise à jour du launcher (port de `solvarix_update.py`) : interroge le site, télécharge l'installateur
//! et le lance. Jamais de retour en arrière : seule une version STRICTEMENT plus récente est proposée.
use anyhow::{anyhow, bail, Result};
use futures::StreamExt;
use serde_json::{json, Value};
use std::io::Write;
use std::time::Duration;

use crate::config::{self, VERSION};
use crate::net;

/// Adresse du site (surchargeable dans config.json avec la clé `update_url`, comme en Python).
const SITE: &str = "https://solvarixlauncher.netlify.app";

fn site() -> String {
    let c = config::Config::load();
    c.extra
        .get("update_url")
        .and_then(Value::as_str)
        .filter(|s| s.starts_with("https://"))
        .unwrap_or(SITE)
        .trim_end_matches('/')
        .to_owned()
}

/// « v1.3.5 », « 1.0.0-beta » → [1, 3, 5] (les suffixes sont ignorés).
fn parts(v: &str) -> Vec<u64> {
    let s = v.trim().trim_start_matches(['v', 'V']);
    let core = s.split(|c: char| !(c.is_ascii_digit() || c == '.')).next().unwrap_or("");
    core.split('.').filter_map(|p| p.parse().ok()).collect()
}

/// `remote` est-elle strictement plus récente que `local` ?
pub fn is_newer(remote: &str, local: &str) -> bool {
    let (mut r, mut l) = (parts(remote), parts(local));
    if r.is_empty() {
        return false;
    }
    let n = r.len().max(l.len());
    r.resize(n, 0);
    l.resize(n, 0);
    r > l
}

/// Beta, alpha, rc, preview : jamais proposees comme mise a jour (le site les filtre deja, on re-verifie ici).
pub fn is_beta(tag: &str) -> bool {
    let t = tag.to_lowercase();
    ["beta", "alpha", "preview", "snapshot", "-rc", ".rc", "-pre", "-dev"].iter().any(|m| t.contains(m))
}

#[cfg(windows)]
const OS_KEYS: &[&str] = &["windows_setup", "windows"];
#[cfg(target_os = "macos")]
const OS_KEYS: &[&str] = &["macos"];
#[cfg(all(not(windows), not(target_os = "macos")))]
const OS_KEYS: &[&str] = &["linux_deb", "linux"];

fn asset_for_os(d: &Value) -> Option<(&'static str, Value)> {
    let a = d.get("assets")?;
    OS_KEYS.iter().find_map(|k| a.get(*k).filter(|x| x["download_url"].is_string()).map(|x| (*k, x.clone())))
}

fn absolute(url: &str) -> String {
    if url.starts_with('/') { format!("{}{}", site(), url) } else { url.to_owned() }
}

/// Vérifie la dernière release. `available` = true seulement si une version plus récente existe pour ce système.
pub async fn check() -> Result<Value> {
    let r = net::client()
        .get(format!("{}/api/latest", site()))
        .timeout(Duration::from_secs(6))
        .send()
        .await?;
    if !r.status().is_success() {
        bail!("HTTP {}", r.status());
    }
    let d: Value = r.json().await?;
    let tag = d["tag_name"].as_str().or(d["version"].as_str()).unwrap_or("").to_owned();
    let found = asset_for_os(&d);
    let beta = d["prerelease"].as_bool().unwrap_or(false) || is_beta(&tag);
    let available = found.is_some() && !beta && is_newer(&tag, VERSION);
    let (key, asset) = found.unwrap_or(("", Value::Null));
    Ok(json!({
        "available": available,
        "current": VERSION,
        "version": tag,
        "notes": d["body"],
        "asset_key": key,
        "asset_name": asset["name"],
        "asset_size": asset["size"],
    }))
}

/// Skin de la semaine (celui d'un joueur du launcher, change chaque lundi) : GET /api/skin-week.
pub async fn skin_week() -> Result<Value> {
    let r = net::client().get(format!("{}/api/skin-week", site())).timeout(Duration::from_secs(8)).send().await?;
    if !r.status().is_success() { bail!("HTTP {}", r.status()); }
    Ok(r.json().await?)
}

/// Partage (skin = Some) ou retire (None) le skin du joueur : POST/DELETE /api/skin-submit.
pub async fn skin_share(name: &str, token: &str, skin: Option<(&str, &str)>) -> Result<()> {
    let c = net::client();
    let url = format!("{}/api/skin-submit", site());
    let req = match skin {
        Some((png_b64, model)) => c.post(url).json(&json!({"name": name, "token": token, "skin": png_b64, "model": model})),
        None => c.delete(url).json(&json!({"name": name, "token": token})),
    };
    let r = req.timeout(Duration::from_secs(10)).send().await?;
    if !r.status().is_success() {
        let d: Value = r.json().await.unwrap_or(Value::Null);
        bail!("{}", d["error"].as_str().unwrap_or("le site a refusé le skin"));
    }
    Ok(())
}

/// Télécharge l'installateur dans le dossier temporaire (progression via l'événement `update-progress`).
pub async fn download(app: &tauri::AppHandle) -> Result<std::path::PathBuf> {
    use tauri::Emitter;
    let d: Value = net::get_json(&format!("{}/api/latest", site())).await?;
    let tag = d["tag_name"].as_str().or(d["version"].as_str()).unwrap_or("");
    if d["prerelease"].as_bool().unwrap_or(false) || is_beta(tag) {
        bail!("la derniere version proposee est une beta, mise a jour ignoree");
    }
    let (_, a) = asset_for_os(&d).ok_or_else(|| anyhow!("aucun fichier pour ce système"))?;
    let name = a["name"].as_str().unwrap_or("SolvarixUpdate.bin").replace(['/', '\\'], "_");
    let dest = std::env::temp_dir().join(format!("SolvarixUpdate_{name}"));
    let r = net::client()
        .get(absolute(a["download_url"].as_str().unwrap_or("/api/download")))
        .timeout(Duration::from_secs(900))
        .send()
        .await?;
    if !r.status().is_success() {
        bail!("HTTP {}", r.status());
    }
    let total = r.content_length().or(a["size"].as_u64()).unwrap_or(0);
    let mut f = std::fs::File::create(&dest)?;
    let (mut got, mut last) = (0u64, 0u64);
    let mut s = r.bytes_stream();
    while let Some(chunk) = s.next().await {
        let c = chunk?;
        f.write_all(&c)?;
        got += c.len() as u64;
        let pct = if total > 0 { (got * 100 / total).min(99) } else { 0 };
        if pct != last {
            last = pct;
            let _ = app.emit("update-progress", pct);
        }
    }
    drop(f);
    if std::fs::metadata(&dest)?.len() < 1_000_000 {
        let _ = std::fs::remove_file(&dest);
        bail!("fichier téléchargé trop petit");
    }
    let _ = app.emit("update-progress", 100);
    Ok(dest)
}

/// Lance l'installateur téléchargé (Windows) ou ouvre le fichier (Linux / macOS). L'appelant quitte ensuite l'appli.
pub fn launch(path: &std::path::Path) -> Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP : l'installateur survit à la fermeture du launcher
        std::process::Command::new(path).creation_flags(0x0000_0008 | 0x0000_0200).spawn()?;
    }
    #[cfg(not(windows))]
    {
        open::that_detached(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{is_beta, is_newer};

    #[test]
    fn betas_jamais_proposees() {
        assert!(is_beta("v26.12.2-beta"));
        assert!(is_beta("26.12.2 Beta 3"));
        assert!(is_beta("v27.0.0-rc1"));
        assert!(!is_beta("v26.12.1"));
        assert!(!is_beta("26.12.0"));
    }

    #[test]
    fn versions() {
        assert!(is_newer("v1.3.6", "1.3.5"));
        assert!(is_newer("1.10.0", "1.9.9"));
        assert!(is_newer("2.0", "1.9.9"));
        assert!(!is_newer("1.3.5", "1.5.0"));
        assert!(!is_newer("v1.5.0", "1.5.0"));
        assert!(!is_newer("1.5", "1.5.0"));
        assert!(!is_newer("", "1.5.0"));
    }
}
