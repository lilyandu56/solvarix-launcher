//! Serveurs moddés SANS taper d'IP, et plus généralement n'importe quel modpack Modrinth (.mrpack).
//! Un serveur moddé distribue un pack : mods + config + liste de serveurs (servers.dat) déjà remplie. On installe ce pack en un clic
//! (instance à part, bon loader, bonne version de Minecraft, mods téléchargés et vérifiés), puis on lit l'adresse dans servers.dat :
//! elle va dans le champ `server` de l'instance et le lancement s'y connecte tout seul.
//! Le loader (Fabric, Quilt, Forge, NeoForge) est installé au premier lancement par `install::ensure_installed`.
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, State};

use crate::config::{self, Instance};
use crate::net::{client, download_all, Dl, Reporter};
use crate::{err, nbt, AppState, Res};

const API: &str = "https://api.modrinth.com/v2";
/// Hôtes autorisés par la spécification .mrpack pour les téléchargements de fichiers
pub const ALLOWED: &[&str] = &["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"];
/// Clé de dépendance du pack -> loader de l'instance (même ordre de priorité que la version Python)
const LOADER_KEYS: &[(&str, &str)] = &[("fabric-loader", "fabric"), ("quilt-loader", "quilt"), ("neoforge", "neoforge"), ("forge", "forge")];

static BUSY: AtomicBool = AtomicBool::new(false);

/// Chemin relatif sûr sous le dossier de jeu : refuse les chemins absolus, les lecteurs (C:), les « .. » et les flux NTFS (:).
pub fn safe_rel(rel: &str) -> Option<PathBuf> {
    if rel.is_empty() || rel.starts_with(['/', '\\']) || rel.contains(':') || rel.contains('\0') {
        return None;
    }
    let mut out = PathBuf::new();
    for part in rel.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => return None,
            p => out.push(p),
        }
    }
    // double contrôle avec l'analyse de chemin du système
    if out.as_os_str().is_empty() || out.components().any(|c| !matches!(c, Component::Normal(_))) {
        return None;
    }
    Some(out)
}

/// Lien de téléchargement autorisé : https et hôte de la liste blanche
pub fn url_allowed(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some_and(|h| ALLOWED.contains(&h.to_ascii_lowercase().as_str())))
}

/// (version de Minecraft, loader, version du loader) d'après `dependencies`
pub fn pack_loader(idx: &Value) -> (String, String, String) {
    let d = &idx["dependencies"];
    let mc = d["minecraft"].as_str().unwrap_or("").to_owned();
    for (k, l) in LOADER_KEYS {
        if let Some(v) = d.get(*k) {
            return (mc, (*l).to_owned(), v.as_str().unwrap_or("").to_owned());
        }
    }
    (mc, "vanilla".into(), String::new())
}

/// Un fichier à télécharger : premier lien autorisé + liens de secours
#[derive(Debug)]
pub struct PackFile {
    pub dl: Dl,
    pub alt: Vec<String>,
}

/// Liste des fichiers du pack à télécharger dans `gamedir`. Les fichiers « client: unsupported » et les chemins hostiles
/// sont ignorés (retournés dans le 2e élément pour le journal) ; un fichier sans lien autorisé fait échouer l'installation.
pub fn plan_files(idx: &Value, gamedir: &Path) -> Result<(Vec<PackFile>, Vec<String>)> {
    let mut out = Vec::new();
    let mut skipped = Vec::new();
    for f in idx["files"].as_array().into_iter().flatten() {
        if f["env"]["client"].as_str() == Some("unsupported") {
            continue;
        }
        let path = f["path"].as_str().unwrap_or("");
        let Some(rel) = safe_rel(path) else {
            skipped.push(path.to_owned());
            continue;
        };
        let urls: Vec<String> = f["downloads"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
        if urls.is_empty() {
            bail!("aucun lien : {path}");
        }
        let mut ok = urls.iter().filter(|u| url_allowed(u)).cloned();
        let Some(first) = ok.next() else {
            let host = reqwest::Url::parse(&urls[0]).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_default();
            bail!("hôte non autorisé : {host} ({path})");
        };
        let sha1 = f["hashes"]["sha1"].as_str().map(|s| s.to_ascii_lowercase());
        out.push(PackFile { dl: Dl::new(first, gamedir.join(rel), sha1, f["fileSize"].as_u64()), alt: ok.collect() });
    }
    Ok((out, skipped))
}

/// Copie `overrides/` puis `client-overrides/` (qui gagne) dans le dossier de jeu. Les entrées hostiles sont ignorées.
pub fn extract_overrides<R: std::io::Read + std::io::Seek>(z: &mut zip::ZipArchive<R>, gamedir: &Path) -> Result<usize> {
    let mut n = 0;
    for pre in ["overrides/", "client-overrides/"] {
        for k in 0..z.len() {
            let mut e = z.by_index(k)?;
            let name = e.name().to_owned();
            let Some(rel) = name.strip_prefix(pre) else { continue };
            if e.is_dir() || rel.is_empty() || rel.ends_with('/') {
                continue;
            }
            let Some(rel) = safe_rel(rel) else { continue }; // entrée hostile (../) : ignorée
            let dest = gamedir.join(rel);
            if let Some(p) = dest.parent() {
                std::fs::create_dir_all(p)?;
            }
            let mut out = std::fs::File::create(&dest).with_context(|| format!("écriture de {}", dest.display()))?;
            std::io::copy(&mut e, &mut out)?;
            n += 1;
        }
    }
    Ok(n)
}

pub fn read_index<R: std::io::Read + std::io::Seek>(z: &mut zip::ZipArchive<R>) -> Result<Value> {
    let mut s = String::new();
    z.by_name("modrinth.index.json").map_err(|_| anyhow!("ce fichier n'est pas un pack Modrinth (modrinth.index.json absent)"))?
        .read_to_string(&mut s)?;
    let v: Value = serde_json::from_str(s.trim_start_matches('\u{feff}'))?;
    if v["formatVersion"].as_i64().is_some_and(|f| f != 1) {
        bail!("format de pack non pris en charge ({})", v["formatVersion"]);
    }
    Ok(v)
}

/// Nom d'instance libre, comme la version Python (caractères interdits remplacés, 60 caractères max, suffixe (2), (3)…)
pub fn unique_name(wanted: &str, taken: &[String]) -> String {
    let clean: String = wanted.trim().chars().map(|c| if r#"\/:*?"<>|"#.contains(c) || c.is_control() { '_' } else { c }).take(60).collect();
    let base = if clean.trim().is_empty() { "Serveur moddé".to_owned() } else { clean.trim().to_owned() };
    let mut name = base.clone();
    let mut k = 2;
    while taken.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
        name = format!("{base} ({k})");
        k += 1;
    }
    name
}

/// Installe le .mrpack dans `gamedir`. Retourne l'index du pack et les serveurs lus dans servers.dat.
pub async fn install_mrpack(mrpack: &Path, gamedir: &Path, rep: &Reporter) -> Result<(Value, Vec<(String, String)>)> {
    let p = mrpack.to_path_buf();
    let idx = tokio::task::spawn_blocking(move || -> Result<Value> {
        let mut z = zip::ZipArchive::new(std::fs::File::open(&p)?)?;
        read_index(&mut z)
    }).await??;
    std::fs::create_dir_all(gamedir)?;
    let (files, skipped) = plan_files(&idx, gamedir)?;
    for s in &skipped {
        rep.log(&format!("Chemin refusé dans le pack (ignoré) : {s}"));
    }
    let label = "Téléchargement des mods";
    if let Err(e) = download_all(files.iter().map(|f| f.dl.clone()).collect(), rep, label).await {
        // liens de secours pour ce qui manque encore (download_all ne retélécharge pas les fichiers déjà complets)
        if files.iter().all(|f| f.alt.is_empty()) {
            return Err(e);
        }
        let alt: Vec<Dl> = files.iter().map(|f| Dl { url: f.alt.first().unwrap_or(&f.dl.url).clone(), ..f.dl.clone() }).collect();
        rep.log(&format!("Nouvel essai avec les liens de secours : {e}"));
        download_all(alt, rep, label).await?;
    }
    rep.status("Copie de la configuration du serveur...");
    let (p, g) = (mrpack.to_path_buf(), gamedir.to_path_buf());
    let n = tokio::task::spawn_blocking(move || -> Result<usize> {
        let mut z = zip::ZipArchive::new(std::fs::File::open(&p)?)?;
        extract_overrides(&mut z, &g)
    }).await??;
    rep.log(&format!("Pack : {} fichier(s) téléchargé(s), {n} fichier(s) de configuration copiés", files.len()));
    Ok((idx, nbt::read_servers(&gamedir.join("servers.dat"))))
}

/// Télécharge le fichier .mrpack de la dernière version d'un projet Modrinth
async fn fetch_project(pid: &str, dest: &Path, rep: &Reporter) -> Result<()> {
    let vs: Value = client().get(format!("{API}/project/{pid}/version")).send().await?.error_for_status()?.json().await?;
    let v = vs.as_array().and_then(|a| a.first()).ok_or_else(|| anyhow!("Aucune version disponible."))?;
    let files = v["files"].as_array().ok_or_else(|| anyhow!("version sans fichier"))?;
    let f = files.iter().find(|f| f["primary"].as_bool() == Some(true)).or(files.first()).ok_or_else(|| anyhow!("version sans fichier"))?;
    let url = f["url"].as_str().unwrap_or("");
    if !url_allowed(url) {
        bail!("hôte non autorisé : {url}");
    }
    rep.status("Téléchargement du pack...");
    download_all(vec![Dl::new(url, dest.to_path_buf(), f["hashes"]["sha1"].as_str().map(str::to_owned), f["size"].as_u64())], rep, "Pack").await?;
    Ok(())
}

/// Déroulé complet : récupère le pack, crée l'instance, installe les fichiers, lit l'adresse du serveur.
async fn install_flow(st: &AppState, source: Source, rep: &Reporter) -> Result<Value> {
    let tmp = std::env::temp_dir().join(format!("solvarixpack_{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&tmp)?;
    let res = async {
        let (mp, title) = match &source {
            Source::File(p) => (p.clone(), None),
            Source::Project { id, title } => {
                let d = tmp.join("pack.mrpack");
                fetch_project(id, &d, rep).await?;
                (d, title.clone())
            }
        };
        let p = mp.clone();
        let idx = tokio::task::spawn_blocking(move || -> Result<Value> { read_index(&mut zip::ZipArchive::new(std::fs::File::open(&p)?)?) }).await??;
        let (mc, loader, loader_version) = pack_loader(&idx);
        if mc.is_empty() {
            bail!("Ce pack n'indique pas de version de Minecraft.");
        }
        let wanted = title.filter(|t| !t.trim().is_empty()).or_else(|| idx["name"].as_str().map(str::to_owned)).unwrap_or_default();
        let taken: Vec<String> = st.cfg().instances.iter().map(|i| i.name.clone()).collect();
        let mut taken_dirs = taken.clone();
        // un dossier existant (instance supprimée sans ses fichiers) n'est jamais réutilisé
        for e in std::fs::read_dir(config::instances_dir()).into_iter().flatten().flatten() {
            taken_dirs.push(e.file_name().to_string_lossy().into_owned());
        }
        let name = unique_name(&wanted, &taken_dirs);
        let gd = config::instances_dir().join(&name);
        rep.log(&format!("Installation du pack « {wanted} » ({loader} {mc}) dans {}", gd.display()));
        let installed = install_mrpack(&mp, &gd, rep).await;
        let (idx, servers) = match installed {
            Ok(x) => x,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&gd);
                return Err(e);
            }
        };
        let ram = (config::total_ram_mb().saturating_sub(2048)).clamp(3072, 6144) as u32;
        let pack = idx["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(&name).to_owned();
        let server = servers.first().map(|s| s.1.clone()).unwrap_or_default();
        let mut extra = serde_json::Map::new();
        extra.insert("modserver".into(), json!(true));
        extra.insert("pack".into(), json!(pack));
        if !loader_version.is_empty() {
            // version exacte du loader voulue par le pack (Forge / NeoForge en ont besoin)
            extra.insert("loader_version".into(), json!(loader_version));
        }
        if let Some(v) = idx["versionId"].as_str() {
            extra.insert("pack_version".into(), json!(v));
        }
        let inst = Instance {
            name: name.clone(), mc_version: mc.clone(), loader: loader.clone(), ram, server: server.clone(),
            gamedir: gd.display().to_string(), extra, ..Default::default()
        };
        st.edit(|c| {
            c.instances.push(inst);
            c.last = name.clone();
        }).map_err(anyhow::Error::msg)?;
        Ok(json!({"name": name, "pack": pack, "server": server, "servers": servers.len(), "mc": mc, "loader": loader}))
    }.await;
    let _ = std::fs::remove_dir_all(&tmp);
    res
}

enum Source {
    File(PathBuf),
    Project { id: String, title: Option<String> },
}

async fn run_install(app: AppHandle, st: &AppState, source: Source) -> Res<Value> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("Une installation est déjà en cours.".into());
    }
    let rep = Reporter::new(app);
    let r = install_flow(st, source, &rep).await;
    BUSY.store(false, Ordering::SeqCst);
    rep.progress("", 0, 0);
    r.map_err(|e| format!("{e:#}"))
}

/// Recherche de packs (project_type:modpack) sur Modrinth
#[tauri::command]
pub(crate) async fn mp_search(query: String, offset: u32) -> Res<Value> {
    let facets = json!([["project_type:modpack"]]).to_string();
    let idx = if query.trim().is_empty() { "downloads" } else { "relevance" };
    let r = client().get(format!("{API}/search"))
        .query(&[("query", query.trim()), ("facets", &facets), ("limit", "20"), ("offset", &offset.to_string()), ("index", idx)])
        .send().await.map_err(err)?.error_for_status().map_err(err)?;
    r.json().await.map_err(err)
}

/// Installe la dernière version d'un pack Modrinth comme nouvelle instance
#[tauri::command]
pub(crate) async fn mp_install(app: AppHandle, state: State<'_, AppState>, project_id: String, title: String) -> Res<Value> {
    if project_id.is_empty() || !project_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("identifiant de projet invalide".into());
    }
    run_install(app, &state, Source::Project { id: project_id, title: Some(title) }).await
}

/// Importe un fichier .mrpack choisi par l'utilisateur. None = annulé.
#[tauri::command]
pub(crate) async fn mp_import(app: AppHandle, state: State<'_, AppState>) -> Res<Option<Value>> {
    let Some(f) = crate::pick_files(&app, "Modrinth pack", &["mrpack"]).await.into_iter().next() else { return Ok(None) };
    run_install(app, &state, Source::File(f)).await.map(Some)
}

/// Instances installées depuis un pack de serveur
#[tauri::command]
pub(crate) fn mp_list(state: State<AppState>) -> Vec<Value> {
    state.cfg().instances.iter().filter(|i| i.extra.get("modserver").and_then(Value::as_bool).unwrap_or(false))
        .map(|i| json!({"name": i.name, "pack": i.extra.get("pack").cloned().unwrap_or(json!(i.name)), "mc": i.mc_version, "loader": i.loader, "server": i.server}))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn hostile_paths_refused() {
        assert_eq!(safe_rel("mods/a.jar"), Some(PathBuf::from("mods").join("a.jar")));
        assert_eq!(safe_rel("config/./x.toml"), Some(PathBuf::from("config").join("x.toml")));
        for bad in ["../x.jar", "mods/../../x", "/etc/passwd", "\\Windows\\x", "C:\\x.dll", "C:x", "mods\\..\\..\\x", "", ".", "a/..", "x.jar:ads", "a\0b"] {
            assert!(safe_rel(bad).is_none(), "{bad:?} devrait être refusé");
        }
    }

    #[test]
    fn allowed_hosts() {
        assert!(url_allowed("https://cdn.modrinth.com/data/AANobbMI/versions/x/sodium.jar"));
        assert!(url_allowed("https://github.com/a/b/releases/download/1/x.jar"));
        assert!(url_allowed("https://CDN.MODRINTH.COM/x"));
        assert!(!url_allowed("http://cdn.modrinth.com/x.jar"));          // pas de https
        assert!(!url_allowed("https://evil.com/x.jar"));
        assert!(!url_allowed("https://cdn.modrinth.com.evil.com/x.jar")); // faux sous-domaine
        assert!(!url_allowed("https://evil.com/@cdn.modrinth.com/x"));
        assert!(!url_allowed("https://cdn.modrinth.com@evil.com/x"));
        assert!(!url_allowed("file:///C:/x.jar"));
        assert!(!url_allowed("pas une url"));
    }

    #[test]
    fn loader_and_names() {
        let idx = json!({"dependencies": {"minecraft": "1.20.1", "forge": "47.2.0"}});
        assert_eq!(pack_loader(&idx), ("1.20.1".into(), "forge".into(), "47.2.0".into()));
        let idx = json!({"dependencies": {"minecraft": "1.21.1", "fabric-loader": "0.16.5"}});
        assert_eq!(pack_loader(&idx).1, "fabric");
        assert_eq!(pack_loader(&json!({"dependencies": {"minecraft": "1.8.9"}})).1, "vanilla");
        let taken = vec!["Pack".to_string(), "Pack (2)".to_string()];
        assert_eq!(unique_name("Pack", &taken), "Pack (3)");
        assert_eq!(unique_name("a/b:c", &taken), "a_b_c");
        assert_eq!(unique_name("   ", &taken), "Serveur moddé");
    }

    fn sample_pack(files: Value) -> Vec<u8> {
        let idx = json!({"formatVersion": 1, "game": "minecraft", "versionId": "1.0", "name": "Test Pack",
                         "dependencies": {"minecraft": "1.20.1", "fabric-loader": "0.15.0"}, "files": files});
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("modrinth.index.json", o).unwrap();
        z.write_all(idx.to_string().as_bytes()).unwrap();
        for (n, d) in [("overrides/config/a.txt", "base"), ("overrides/options.txt", "o"), ("client-overrides/config/a.txt", "client"),
                       ("overrides/../evil.txt", "x"), ("overrides/C:/evil.txt", "x"), ("overrides//abs.txt", "x"), ("other/b.txt", "x")] {
            z.start_file(n, o).unwrap();
            z.write_all(d.as_bytes()).unwrap();
        }
        let servers = nbt::write("", &nbt::Tag::Compound(vec![("servers".into(), nbt::Tag::List(10, vec![nbt::Tag::Compound(vec![
            ("name".into(), nbt::Tag::String("Mon serveur".into())), ("ip".into(), nbt::Tag::String("play.pack.fr".into()))])]))]));
        z.start_file("overrides/servers.dat", o).unwrap();
        z.write_all(&servers).unwrap();
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn plan_and_overrides() {
        let gd = std::env::temp_dir().join(format!("solvarix-mrpack-{}", uuid::Uuid::new_v4().simple()));
        let files = json!([
            {"path": "mods/ok.jar", "hashes": {"sha1": "ABC"}, "downloads": ["https://evil.com/ok.jar", "https://cdn.modrinth.com/ok.jar", "https://github.com/ok.jar"], "fileSize": 10},
            {"path": "mods/server-only.jar", "env": {"client": "unsupported", "server": "required"}, "downloads": ["https://cdn.modrinth.com/s.jar"]},
            {"path": "../../evil.jar", "downloads": ["https://cdn.modrinth.com/e.jar"]},
        ]);
        let bytes = sample_pack(files);
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let idx = read_index(&mut z).unwrap();
        let (plan, skipped) = plan_files(&idx, &gd).unwrap();
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].dl.url, "https://cdn.modrinth.com/ok.jar");
        assert_eq!(plan[0].alt, vec!["https://github.com/ok.jar".to_string()]);
        assert_eq!(plan[0].dl.path, gd.join("mods").join("ok.jar"));
        assert_eq!(plan[0].dl.sha1.as_deref(), Some("abc"));
        assert_eq!(skipped, vec!["../../evil.jar".to_string()]);

        // aucun lien autorisé : refus
        let bad = json!({"files": [{"path": "mods/x.jar", "downloads": ["https://evil.com/x.jar"]}]});
        assert!(plan_files(&bad, &gd).unwrap_err().to_string().contains("evil.com"));

        let n = extract_overrides(&mut z, &gd).unwrap();
        assert_eq!(n, 4); // a.txt, options.txt, servers.dat, puis a.txt (client)
        assert_eq!(std::fs::read_to_string(gd.join("config/a.txt")).unwrap(), "client");
        assert!(gd.join("options.txt").exists());
        assert!(!gd.join("b.txt").exists() && !gd.join("other").exists());
        assert!(!gd.parent().unwrap().join("evil.txt").exists());
        assert!(!gd.join("evil.txt").exists());
        assert_eq!(nbt::read_servers(&gd.join("servers.dat")), vec![("Mon serveur".to_string(), "play.pack.fr".to_string())]);
        let _ = std::fs::remove_dir_all(&gd);
    }

    #[test]
    fn not_a_pack() {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        z.start_file("x.txt", zip::write::SimpleFileOptions::default()).unwrap();
        let bytes = z.finish().unwrap().into_inner();
        assert!(read_index(&mut zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap()).is_err());
    }
}
