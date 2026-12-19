//! Loader Solvarix : Fabric Loader + le jar « solvarix-loader » (qui embarque SolvarixSync), publié dans les releases
//! GitHub du dépôt (tags `loader-vAA.MM.patch`). Installé automatiquement, mis à jour au démarrage du launcher.
//! Le jeton GitHub est lu UNIQUEMENT dans la variable d'environnement GITHUB_TOKEN (jamais écrit dans le code).
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

use crate::config;
use crate::net;

const REPO: &str = "lilyandu56/SolvarixLauncher";
const TAG_PREFIX: &str = "loader-v";
const JAR_PREFIX: &str = "solvarix-loader-";

fn token() -> Option<String> {
    std::env::var("GITHUB_TOKEN").ok().map(|t| t.trim().to_owned()).filter(|t| !t.is_empty())
}

fn dir() -> PathBuf { config::root().join("loader") }
fn cached_jar(mc: &str) -> PathBuf { dir().join(config::safe_name(mc)).join("solvarix-loader.jar") }
fn state_path() -> PathBuf { dir().join("state.json") }

/// « loader-v26.12.1 » → « 26.12.1 »
pub fn version_of(tag: &str) -> &str { tag.strip_prefix(TAG_PREFIX).unwrap_or(tag) }

/// Release de loader la plus récente (hors brouillons et préversions), parmi la liste renvoyée par l'API GitHub.
pub fn pick_release(rels: &Value) -> Option<&Value> {
    rels.as_array()?.iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false) && !r["prerelease"].as_bool().unwrap_or(false))
        .filter(|r| r["tag_name"].as_str().is_some_and(|t| t.starts_with(TAG_PREFIX)))
        .max_by(|a, b| a["published_at"].as_str().unwrap_or("").cmp(b["published_at"].as_str().unwrap_or("")))
}

/// Jar du loader pour une version de Minecraft : `solvarix-loader-<mc>.jar` (ou `-<mc>-<n>.jar`), sinon `solvarix-loader-all.jar`.
pub fn pick_asset<'a>(rel: &'a Value, mc: &str) -> Option<&'a Value> {
    let assets = rel["assets"].as_array()?;
    let exact = format!("{JAR_PREFIX}{mc}");
    let hit = |p: &str| assets.iter().find(|a| a["name"].as_str().is_some_and(|n| {
        n.ends_with(".jar") && n.strip_prefix(p).is_some_and(|rest| rest.starts_with('.') || rest.starts_with('-'))
    }));
    hit(&exact).or_else(|| hit(&format!("{JAR_PREFIX}all")))
}

/// Jar du pont Fabric pour une version de Minecraft : `solvarix-bridge-<mc>.jar`, dans la meme release que le loader.
pub fn pick_bridge<'a>(rel: &'a Value, mc: &str) -> Option<&'a Value> {
    let want = format!("solvarix-bridge-{mc}.jar");
    rel["assets"].as_array()?.iter().find(|a| a["name"].as_str() == Some(want.as_str()))
}

const FABRIC_API_MAVEN: &str = "https://maven.fabricmc.net/net/fabricmc/fabric-api/fabric-api";

fn cached_bridge(mc: &str) -> PathBuf { dir().join(config::safe_name(mc)).join("solvarix-bridge.jar") }
fn cached_fabric_api(mc: &str) -> PathBuf { dir().join(config::safe_name(mc)).join("fabric-api.jar") }

/// Version de Fabric API pour une version de Minecraft, lue dans maven-metadata.xml (la derniere `X+<mc>`).
pub fn fabric_api_version(metadata_xml: &str, mc: &str) -> Option<String> {
    let tail = format!("+{mc}");
    metadata_xml.lines().map(str::trim)
        .filter_map(|l| l.strip_prefix("<version>")?.strip_suffix("</version>"))
        .filter(|v| v.ends_with(tail.as_str()))
        .last()
        .map(str::to_owned)
}

async fn fetch_fabric_api(mc: &str) -> Result<()> {
    let xml = net::client().get(format!("{FABRIC_API_MAVEN}/maven-metadata.xml")).send().await?.error_for_status()?.text().await?;
    let v = fabric_api_version(&xml, mc).ok_or_else(|| anyhow!("pas de Fabric API pour {mc}"))?;
    let bytes = net::client().get(format!("{FABRIC_API_MAVEN}/{v}/fabric-api-{v}.jar")).send().await?.error_for_status()?.bytes().await?;
    if bytes.len() < 1024 || &bytes[..2] != b"PK" { return Err(anyhow!("fabric-api invalide")); }
    let to = cached_fabric_api(mc);
    std::fs::create_dir_all(to.parent().unwrap())?;
    let tmp = to.with_extension("part");
    std::fs::write(&tmp, &bytes)?;
    std::fs::rename(&tmp, &to)?;
    Ok(())
}

/// Telecharge le pont depuis la release de loader courante (si elle en contient un pour cette version).
async fn refresh_bridge(mc: &str) -> Result<()> {
    let rels = releases().await?;
    let Some(rel) = pick_release(&rels) else { return Ok(()) };
    let Some(asset) = pick_bridge(rel, mc) else { return Ok(()) };
    download(asset, &cached_bridge(mc)).await
}

/// Pont Fabric : copie `solvarix-bridge.jar` et Fabric API dans mods/, a cote de l'ancien jar (qui n'est pas remplace).
/// Fabric API n'est ajoutee que si mods/ n'en contient pas deja une.
async fn install_bridge(mods: &Path, mc: &str) {
    let _ = refresh_bridge(mc).await; // hors-ligne : on garde le pont deja en cache
    let bridge = cached_bridge(mc);
    if !bridge.exists() {
        let _ = std::fs::remove_file(mods.join("solvarix-bridge.jar"));
        return;
    }
    let _ = std::fs::copy(&bridge, mods.join("solvarix-bridge.jar"));
    let has_api = std::fs::read_dir(mods).map(|d| d.flatten().any(|e| e.file_name().to_string_lossy().to_lowercase().starts_with("fabric-api"))).unwrap_or(false);
    if !has_api {
        if !cached_fabric_api(mc).exists() { let _ = fetch_fabric_api(mc).await; }
        if cached_fabric_api(mc).exists() { let _ = std::fs::copy(cached_fabric_api(mc), mods.join("fabric-api.jar")); }
    }
}
async fn releases() -> Result<Value> {
    let mut rq = net::client().get(format!("https://api.github.com/repos/{REPO}/releases?per_page=20"))
        .header("Accept", "application/vnd.github+json").header("X-GitHub-Api-Version", "2022-11-28");
    if let Some(t) = token() { rq = rq.bearer_auth(t); }
    let r = rq.send().await?;
    if !r.status().is_success() { return Err(anyhow!("GitHub : HTTP {}", r.status())); }
    Ok(r.json().await?)
}

async fn download(asset: &Value, to: &Path) -> Result<()> {
    // dépôt privé : l'URL d'API + jeton ; sinon l'adresse publique
    let (url, accept) = match (token(), asset["url"].as_str()) {
        (Some(_), Some(u)) => (u, "application/octet-stream"),
        _ => (asset["browser_download_url"].as_str().ok_or_else(|| anyhow!("asset sans adresse"))?, "*/*"),
    };
    let mut rq = net::client().get(url).header("Accept", accept);
    if let Some(t) = token() { rq = rq.bearer_auth(t); }
    let r = rq.send().await?;
    if !r.status().is_success() { return Err(anyhow!("téléchargement : HTTP {}", r.status())); }
    let bytes = r.bytes().await?;
    if bytes.len() < 1024 || &bytes[..2] != b"PK" { return Err(anyhow!("jar du loader invalide")); }
    std::fs::create_dir_all(to.parent().unwrap())?;
    let tmp = to.with_extension("part");
    std::fs::write(&tmp, &bytes)?;
    std::fs::rename(&tmp, to)?;
    Ok(())
}

fn state() -> Value { std::fs::read(state_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| json!({})) }
fn save_state(s: &Value) { let _ = std::fs::create_dir_all(dir()); let _ = std::fs::write(state_path(), serde_json::to_vec_pretty(s).unwrap_or_default()); }

/// Met le cache à jour pour cette version de Minecraft (télécharge si la release est plus récente). Retourne le tag installé.
pub async fn refresh(mc: &str) -> Result<Option<String>> {
    let rels = releases().await?;
    let Some(rel) = pick_release(&rels) else { return Ok(None) };
    let tag = rel["tag_name"].as_str().unwrap_or("").to_owned();
    let mut st = state();
    let have = st["mc"][mc].as_str().unwrap_or("");
    if cached_jar(mc).exists() && !crate::update::is_newer(version_of(&tag), version_of(have)) { return Ok(Some(have.to_owned())); }
    let Some(asset) = pick_asset(rel, mc) else { return Ok(None) }; // pas de build pour cette version de Minecraft
    download(asset, &cached_jar(mc)).await?;
    st["mc"][mc] = json!(tag);
    st["latest"] = json!(tag);
    save_state(&st);
    Ok(Some(tag))
}

/// Pose le jar du loader dans le dossier des mods de l'instance (remplace l'ancien). Hors ligne : on garde la copie en cache.
pub async fn deploy(mods: &Path, mc: &str) -> Result<()> {
    let _ = refresh(mc).await; // une erreur réseau ne bloque jamais le lancement
    let jar = cached_jar(mc);
    if !jar.exists() { return Ok(()); }
    std::fs::create_dir_all(mods)?;
    for e in std::fs::read_dir(mods)?.flatten() {
        let n = e.file_name().to_string_lossy().to_lowercase();
        if n.starts_with(JAR_PREFIX) || n.starts_with("solvarix-loader") { let _ = std::fs::remove_file(e.path()); }
    }
    std::fs::copy(&jar, mods.join("solvarix-loader.jar"))?;
    install_bridge(mods, mc).await;
    Ok(())
}

/// Au démarrage du launcher : détecte une nouvelle release du loader et met à jour les versions de Minecraft utilisées.
pub async fn startup_update() {
    let mut vers: Vec<String> = config::Config::load().instances.iter().filter(|i| i.loader == "solvarix").map(|i| i.mc_version.clone()).collect();
    vers.sort(); vers.dedup();
    for mc in vers { let _ = refresh(&mc).await; }
    // première installation : on mémorise au moins la dernière release connue
    if state()["latest"].is_null() {
        if let Ok(rels) = releases().await { if let Some(r) = pick_release(&rels) { let mut st = state(); st["latest"] = r["tag_name"].clone(); save_state(&st); } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!([
            {"tag_name": "v26.12.7", "published_at": "2026-12-09T10:00:00Z", "assets": []},
            {"tag_name": "loader-v1.0.0", "published_at": "2026-11-01T10:00:00Z", "assets": [{"name": "solvarix-loader-1.21.1.jar"}]},
            {"tag_name": "loader-v1.1.0", "published_at": "2026-12-01T10:00:00Z", "assets": [{"name": "solvarix-loader-1.21.1.jar"}, {"name": "solvarix-loader-1.20.1-2.jar"}, {"name": "solvarix-loader-all.jar"}]},
            {"tag_name": "loader-v2.0.0", "published_at": "2026-12-05T10:00:00Z", "prerelease": true, "assets": []},
            {"tag_name": "loader-v3.0.0", "published_at": "2026-12-06T10:00:00Z", "draft": true, "assets": []}
        ])
    }

    #[test]
    fn latest_ignores_drafts_prereleases_and_other_tags() {
        let s = sample();
        assert_eq!(pick_release(&s).unwrap()["tag_name"], "loader-v1.1.0");
        assert_eq!(version_of("loader-v1.1.0"), "1.1.0");
    }

    #[test]
    fn asset_per_minecraft_version_with_fallback() {
        let s = sample();
        let r = pick_release(&s).unwrap();
        assert_eq!(pick_asset(r, "1.21.1").unwrap()["name"], "solvarix-loader-1.21.1.jar");
        assert_eq!(pick_asset(r, "1.20.1").unwrap()["name"], "solvarix-loader-1.20.1-2.jar");
        assert_eq!(pick_asset(r, "1.2").unwrap()["name"], "solvarix-loader-all.jar"); // « 1.2 » ne doit pas prendre « 1.21.1 »
    }

    #[test]
    fn fabric_api_picks_latest_for_minecraft_version() {
        let xml = "<metadata><versioning><versions>\n<version>0.169.2+26.4</version>\n<version>0.169.4+26.4</version>\n<version>0.169.4+26.3</version>\n</versions></versioning></metadata>";
        assert_eq!(fabric_api_version(xml, "26.4").as_deref(), Some("0.169.4+26.4"));
        assert_eq!(fabric_api_version(xml, "26.3").as_deref(), Some("0.169.4+26.3"));
        assert!(fabric_api_version(xml, "26.5").is_none());
    }

    #[test]
    fn bridge_asset_matches_exact_name() {
        let rel = json!({"assets": [{"name": "solvarix-loader-26.4.jar"}, {"name": "solvarix-bridge-26.4.jar"}]});
        assert_eq!(pick_bridge(&rel, "26.4").unwrap()["name"], "solvarix-bridge-26.4.jar");
        assert!(pick_bridge(&rel, "26.3").is_none());
    }
}