//! Contenu : actualités Mojang, Modrinth (mods / resource packs / shaders), fichiers locaux, skins, sauvegardes.
use anyhow::{anyhow, bail, Result};
use base64::Engine;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::config::{self, Config, Instance};
use crate::net::{self, client, download_all, Dl, Reporter};

const BASE: &str = "https://launchercontent.mojang.com";

fn img_url(e: &Value, keys: &[&str]) -> String {
    let u = keys.iter().find_map(|k| e.get(*k).and_then(|i| i.get("url")).and_then(Value::as_str)).unwrap_or("");
    if u.is_empty() || u.starts_with("http") { u.to_owned() } else { format!("{BASE}{u}") }
}

/// Les images du cache (ancienne version Python) sont parfois relatives ("/v2/images/...") : on les rend absolues.
fn absolutize_imgs(v: &mut Value) {
    for key in ["news", "java"] {
        for e in v[key].as_array_mut().into_iter().flatten() {
            let fixed = e["img"].as_str().filter(|s| s.starts_with('/')).map(|s| format!("{BASE}{s}"));
            if let Some(u) = fixed { e["img"] = json!(u); }
        }
    }
}

pub fn cached_news() -> Value {
    let mut v: Value = std::fs::read_to_string(config::cache_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
    absolutize_imgs(&mut v);
    v
}

/// Actus + notes de mise à jour. Les anciennes actus du cache (archives de la version Python) sont conservées.
pub async fn fetch_news() -> Result<Value> {
    let old = cached_news();
    let mut seen: HashMap<(String, String), Value> = HashMap::new();
    for e in old["news"].as_array().into_iter().flatten() {
        seen.insert((e["title"].as_str().unwrap_or("").trim().to_lowercase(), e["date"].as_str().unwrap_or("").into()), e.clone());
    }
    let (u1, u2, u3) = (format!("{BASE}/news.json"), format!("{BASE}/v2/news.json"), format!("{BASE}/v2/javaPatchNotes.json"));
    let (n1, n2, jn, lm) = tokio::join!(
        net::get_json::<Value>(&u1),
        net::get_json::<Value>(&u2),
        net::get_json::<Value>(&u3),
        net::get_json::<Value>(crate::install::MANIFEST),
    );
    for feed in [n1, n2].into_iter().flatten() {
        for e in feed["entries"].as_array().into_iter().flatten() {
            let t = e["title"].as_str().unwrap_or("").to_owned();
            let d = e["date"].as_str().unwrap_or("").to_owned();
            seen.insert((t.trim().to_lowercase(), d.clone()), json!({
                "title": t, "text": e["text"].as_str().unwrap_or(""), "tag": e["category"].as_str().unwrap_or("Minecraft"),
                "date": d, "link": e["readMoreLink"].as_str().unwrap_or(""), "img": img_url(e, &["playPageImage", "newsPageImage"]),
            }));
        }
    }
    let mut news: Vec<Value> = seen.into_values().map(|mut e| {
        if let Some(s) = e["img"].as_str() { if !s.is_empty() && !s.starts_with("http") { e["img"] = json!(format!("{BASE}{s}")); } }
        e
    }).collect();
    news.sort_by(|a, b| b["date"].as_str().unwrap_or("").cmp(a["date"].as_str().unwrap_or("")));
    let java: Vec<Value> = match jn {
        Ok(j) => j["entries"].as_array().into_iter().flatten().map(|e| json!({
            "title": e["title"].as_str().unwrap_or(""), "version": e["version"].as_str().unwrap_or(""), "type": e["type"].as_str().unwrap_or(""),
            "date": e["date"].as_str().unwrap_or(""), "body": e["body"].as_str().or(e["shortText"].as_str()).unwrap_or(""),
            "img": img_url(e, &["image"]),
        })).collect(),
        Err(_) => old["java"].as_array().cloned().unwrap_or_default(),
    };
    let latest = lm.map(|m| m["latest"].clone()).unwrap_or_else(|_| old["latest"].clone());
    let mut out = old.clone();
    if !out.is_object() { out = json!({}); }
    out["ts"] = json!(chrono::Utc::now().timestamp());
    out["news"] = json!(news);
    out["java"] = json!(java);
    out["latest"] = latest;
    if !news.is_empty() {
        let _ = std::fs::write(config::cache_path(), serde_json::to_vec(&out)?);
    }
    Ok(out)
}

const MR: &str = "https://api.modrinth.com/v2";

pub fn type_dir(kind: &str) -> &'static str {
    match kind {
        "resourcepack" => "resourcepacks",
        "shader" => "shaderpacks",
        _ => "mods",
    }
}

pub fn instance_content_dir(config: &Config, instance: &Instance) -> PathBuf {
    let game_dir = config.gamedir(instance);
    if game_dir == config::mc_dir() {
        config::instances_dir().join(config::safe_name(&instance.name))
    } else {
        game_dir
    }
}

pub fn instance_mods_dir(config: &Config, instance: &Instance) -> PathBuf {
    instance_content_dir(config, instance).join("mods")
}

pub fn prepare_instance_mods(config: &Config, instance: &Instance) -> Result<PathBuf> {
    let mods = instance_mods_dir(config, instance);
    if mods.exists() {
        // Dossier d'instance vide alors que le dossier partagé contient des mods (comme dans le launcher Python) : on les copie une fois.
        let shared = config.gamedir(instance).join("mods");
        let empty = std::fs::read_dir(&mods).map(|mut d| d.next().is_none()).unwrap_or(false);
        if empty && shared != mods && shared.is_dir() {
            for entry in std::fs::read_dir(&shared)? {
                let entry = entry?;
                if entry.path().is_file() {
                    let _ = std::fs::copy(entry.path(), mods.join(entry.file_name()));
                }
            }
        }
        return Ok(mods);
    }
    let shared = config.gamedir(instance).join("mods");
    let temp = mods.with_file_name(format!(".mods-migrate-{}", uuid::Uuid::new_v4().simple()));
    let migrated = (|| -> Result<()> {
        std::fs::create_dir_all(&temp)?;
        if shared != mods && shared.is_dir() {
            for entry in std::fs::read_dir(shared)? {
                let entry = entry?;
                if entry.path().is_file() {
                    std::fs::copy(entry.path(), temp.join(entry.file_name()))?;
                }
            }
        }
        std::fs::rename(&temp, &mods)?;
        Ok(())
    })();
    if let Err(e) = migrated {
        let _ = std::fs::remove_dir_all(&temp);
        if mods.is_dir() { return Ok(mods); }
        return Err(e);
    }
    Ok(mods)
}

pub struct ModStage {
    game_mods: PathBuf,
    backup: PathBuf,
    marker: PathBuf,
    had_backup: bool,
    active: bool,
}

impl ModStage {
    pub fn prepare(game_mods: &Path, instance_mods: &Path) -> Result<Option<Self>> {
        if game_mods == instance_mods {
            return Ok(None);
        }
        let parent = game_mods.parent().ok_or_else(|| anyhow!("Dossier mods du jeu invalide."))?;
        std::fs::create_dir_all(parent)?;
        let backup = parent.join("mods.solvarix-backup");
        let marker = parent.join(".solvarix-mod-stage.json");
        if backup.exists() || marker.exists() {
            bail!("Une restauration des mods partagés est en attente. Redémarre le launcher avant de jouer.");
        }

        let had_backup = game_mods.exists();
        let mut stage = Self { game_mods: game_mods.to_path_buf(), backup, marker, had_backup, active: false };
        if let Err(e) = std::fs::write(&stage.marker, serde_json::to_vec(&json!({"pid": std::process::id()}))?) {
            let _ = std::fs::remove_file(&stage.marker);
            return Err(e.into());
        }
        if had_backup {
            if let Err(e) = std::fs::rename(game_mods, &stage.backup) {
                let _ = std::fs::remove_file(&stage.marker);
                return Err(e.into());
            }
        }
        stage.active = true;

        let prepared = (|| -> Result<()> {
            std::fs::create_dir_all(game_mods)?;
            for entry in std::fs::read_dir(instance_mods).into_iter().flatten().flatten() {
                let file = entry.file_name().to_string_lossy().into_owned();
                if file.ends_with(".disabled") || !entry.path().is_file()
                    || !matches!(entry.path().extension().and_then(|x| x.to_str()), Some("jar" | "zip"))
                {
                    continue;
                }
                std::fs::copy(entry.path(), game_mods.join(entry.file_name()))?;
            }
            Ok(())
        })();
        if let Err(e) = prepared {
            let _ = stage.restore_inner();
            return Err(e);
        }
        Ok(Some(stage))
    }

    fn restore_inner(&self) -> Result<()> {
        if self.game_mods.exists() {
            std::fs::remove_dir_all(&self.game_mods)?;
        }
        if self.had_backup && self.backup.exists() {
            std::fs::rename(&self.backup, &self.game_mods)?;
        }
        std::fs::remove_file(&self.marker).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })?;
        Ok(())
    }

    pub fn restore(mut self) -> Result<()> {
        self.restore_inner()?;
        self.active = false;
        Ok(())
    }
}

impl Drop for ModStage {
    fn drop(&mut self) {
        if self.active {
            let _ = self.restore_inner();
        }
    }
}

pub fn recover_mod_stage() -> Result<()> {
    recover_mod_stage_at(&config::mc_dir())
}

fn recover_mod_stage_at(parent: &Path) -> Result<()> {
    let marker = parent.join(".solvarix-mod-stage.json");
    let backup = parent.join("mods.solvarix-backup");
    if !marker.exists() {
        return Ok(());
    }
    let pid = std::fs::read(&marker).ok()
        .and_then(|data| serde_json::from_slice::<Value>(&data).ok())
        .and_then(|v| v["pid"].as_u64())
        .and_then(|pid| u32::try_from(pid).ok());
    if let Some(pid) = pid {
        let mut system = sysinfo::System::new();
        system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        if system.process(sysinfo::Pid::from_u32(pid)).is_some() {
            return Ok(());
        }
    }
    if !backup.exists() {
        std::fs::remove_file(marker)?;
        return Ok(());
    }
    let game_mods = parent.join("mods");
    if game_mods.exists() {
        std::fs::remove_dir_all(&game_mods)?;
    }
    if backup.exists() {
        std::fs::rename(backup, game_mods)?;
    }
    std::fs::remove_file(marker)?;
    Ok(())
}

fn loaders_for(loader: &str) -> Vec<&'static str> {
    match loader {
        "fabric" | "solvarix" => vec!["fabric"],
        "quilt" => vec!["quilt", "fabric"],
        "forge" => vec!["forge"],
        "neoforge" => vec!["neoforge"],
        "legacyfabric" => vec!["legacy-fabric"],
        _ => vec![],
    }
}

pub async fn mr_search(query: &str, kind: &str, inst: &Instance, offset: u32) -> Result<Value> {
    let mut facets = vec![vec![format!("project_type:{kind}")]];
    if !inst.mc_version.is_empty() {
        facets.push(vec![format!("versions:{}", inst.mc_version)]);
    }
    let lds = loaders_for(&inst.loader);
    if kind == "mod" && !lds.is_empty() {
        facets.push(lds.iter().map(|l| format!("categories:{l}")).collect());
    }
    let r = client().get(format!("{MR}/search"))
        .query(&[("query", query), ("facets", &serde_json::to_string(&facets)?), ("limit", "30"), ("offset", &offset.to_string()),
                 ("index", if query.is_empty() { "downloads" } else { "relevance" })])
        .send().await?.error_for_status()?;
    Ok(r.json().await?)
}

async fn mr_best_version(pid: &str, kind: &str, inst: &Instance) -> Result<Value> {
    let lds = if kind == "mod" { loaders_for(&inst.loader) } else { vec![] };
    let mut q = vec![("game_versions", serde_json::to_string(&[&inst.mc_version])?)];
    if !lds.is_empty() {
        q.push(("loaders", serde_json::to_string(&lds)?));
    }
    let vs: Value = client().get(format!("{MR}/project/{pid}/version")).query(&q).send().await?.error_for_status()?.json().await?;
    let ok = |v: &&Value| v["game_versions"].as_array().is_some_and(|g| g.iter().any(|x| x == inst.mc_version.as_str()))
        && (lds.is_empty() || v["loaders"].as_array().is_some_and(|l| l.iter().any(|x| lds.contains(&x.as_str().unwrap_or("")))));
    let all: Vec<&Value> = vs.as_array().into_iter().flatten().filter(ok).collect();
    all.iter().find(|v| v["version_type"].as_str() == Some("release")).or(all.first())
        .map(|v| (*v).clone())
        .ok_or_else(|| anyhow!("Aucune version compatible avec {} / {}", inst.mc_version, inst.loader))
}

fn primary_file(ver: &Value) -> Option<&Value> {
    let files = ver["files"].as_array()?;
    files.iter().find(|f| f["primary"].as_bool() == Some(true)).or(files.first())
}

/// Installe un projet Modrinth et ses dépendances obligatoires. Retourne les fichiers installés.
pub async fn mr_install(pid: &str, kind: &str, inst: &Instance, gamedir: &Path, rep: &Reporter) -> Result<Vec<String>> {
    let mut stack = vec![(pid.to_owned(), kind.to_owned())];
    let mut seen = HashSet::new();
    let mut installed = Vec::new();
    while let Some((p, k)) = stack.pop() {
        if !seen.insert(p.clone()) {
            continue;
        }
        let ver = match mr_best_version(&p, &k, inst).await {
            Ok(v) => v,
            Err(e) if p != pid => { rep.log(&format!("Dépendance ignorée : {e}")); continue; }
            Err(e) => return Err(e),
        };
        let f = primary_file(&ver).ok_or_else(|| anyhow!("version sans fichier"))?;
        let name = f["filename"].as_str().unwrap_or("fichier.jar").replace(['/', '\\'], "_");
        rep.status(&format!("Téléchargement de {name}..."));
        let dest = gamedir.join(type_dir(&k)).join(&name);
        download_all(vec![Dl::new(f["url"].as_str().unwrap_or(""), dest, f["hashes"]["sha1"].as_str().map(str::to_owned), f["size"].as_u64())], rep, &name).await?;
        installed.push(name);
        for d in ver["dependencies"].as_array().into_iter().flatten() {
            if d["dependency_type"] == "required" {
                if let Some(dp) = d["project_id"].as_str() {
                    stack.push((dp.to_owned(), "mod".into()));
                }
            }
        }
    }
    Ok(installed)
}

/// Mods installés par défaut sur les nouvelles instances Fabric/Quilt : une vraie minimap (Xaero's Minimap)
/// et un toggle fullbright, touche H (options.txt réécrit juste après, Minecraft ne lit la touche qu'au lancement).
const DEFAULT_MODS: &[(&str, &str)] = &[("xaeros-minimap", "Xaero's Minimap"), ("full-brightness-toggle", "Full Brightness Toggle")];
const FULLBRIGHT_KEY: &str = "key_key.fullbrightnesstoggle.key.togglebrightness";

pub async fn install_default_mods(inst: &Instance, gamedir: &Path, rep: &Reporter) -> Result<()> {
    if !matches!(inst.loader.as_str(), "fabric" | "quilt") {
        return Ok(());
    }
    let mut got_fullbright = false;
    for (pid, label) in DEFAULT_MODS {
        match mr_install(pid, "mod", inst, gamedir, rep).await {
            Ok(_) => { rep.log(&format!("{label} installé par défaut.")); if *pid == "full-brightness-toggle" { got_fullbright = true; } }
            Err(e) => rep.log(&format!("{label} non installé (pas de version compatible pour {} / {}) : {e}", inst.mc_version, inst.loader)),
        }
    }
    if got_fullbright {
        let opts = gamedir.join("options.txt");
        let mut lines: Vec<String> = std::fs::read_to_string(&opts).unwrap_or_default().lines().map(str::to_owned).collect();
        lines.retain(|l| !l.starts_with(&format!("{FULLBRIGHT_KEY}:")));
        lines.push(format!("{FULLBRIGHT_KEY}:key.keyboard.h"));
        std::fs::write(&opts, lines.join("\n") + "\n").ok();
    }
    Ok(())
}

/// Met à jour tous les fichiers d'un dossier connus de Modrinth (recherche par hash SHA-1)
/// Met à jour tous les fichiers obsolètes du dossier. Retourne le « changelog » agrégé (une ligne par
/// fichier mis à jour : ancien nom -> nouveau nom), pour l'afficher d'un coup plutôt qu'un simple compteur.
pub(crate) fn fabric_meta(p: &Path) -> Option<Value> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(p).ok()?).ok()?;
    let mut e = z.by_name("fabric.mod.json").ok()?;
    let mut s = String::new();
    std::io::Read::read_to_string(&mut e, &mut s).ok()?;
    serde_json::from_str(&s).ok()
}

/// Vrai si le nouveau jar est compatible (« depends » et « breaks », dans les deux sens) avec les mods actifs.
pub(crate) fn update_compatible(new: &Path, dir: &Path, old: &Path) -> bool {
    crate::compat::compatible(new, dir, old)
}
/// Faux si la mise à jour ferait passer un fichier stable à une beta ou une alpha.
pub(crate) fn keeps_channel(current: &Value, new: &Value) -> bool {
    current["version_type"] != "release" || new["version_type"] == "release"
}

pub async fn mr_update_all(kind: &str, inst: &Instance, gamedir: &Path, rep: &Reporter) -> Result<Vec<String>> {
    let dir = gamedir.join(type_dir(kind));
    let mut files: HashMap<String, PathBuf> = HashMap::new();
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let p = e.path();
        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("");
        if matches!(ext, "jar" | "zip") {
            if let Some(h) = net::sha1_file(&p) {
                files.insert(h, p);
            }
        }
    }
    if files.is_empty() {
        return Ok(vec![]);
    }
    rep.status("Recherche des mises à jour...");
    let lds = loaders_for(&inst.loader);
    let mut body = json!({"hashes": files.keys().collect::<Vec<_>>(), "algorithm": "sha1", "game_versions": [inst.mc_version]});
    body["loaders"] = match kind {
        "mod" => json!(if lds.is_empty() { vec!["fabric"] } else { lds }),
        "resourcepack" => json!(["minecraft"]),
        _ => json!(["iris", "optifine", "canvas", "vanilla"]),
    };
    let res: Value = client().post(format!("{MR}/version_files/update")).json(&body).send().await?.error_for_status()?.json().await?;
    let current: Value = client().post(format!("{MR}/version_files")).json(&json!({"hashes": files.keys().collect::<Vec<_>>(), "algorithm": "sha1"}))
        .send().await?.error_for_status()?.json().await?;
    let mut changelog = Vec::new();
    for (h, path) in &files {
        let Some(nv) = res.get(h).filter(|nv| keeps_channel(&current[h.as_str()], nv)) else { continue };
        let Some(f) = primary_file(nv) else { continue };
        if f["hashes"]["sha1"].as_str() == Some(h.as_str()) {
            continue;
        }
        let name = f["filename"].as_str().unwrap_or("").replace(['/', '\\'], "_");
        if name.is_empty() {
            continue;
        }
        rep.status(&format!("Mise à jour de {name}..."));
        let tmp = dir.join(format!(".upd-{name}"));
        download_all(vec![Dl::new(f["url"].as_str().unwrap_or(""), tmp.clone(), f["hashes"]["sha1"].as_str().map(str::to_owned), None)], rep, &name).await?;
        if !update_compatible(&tmp, &dir, path) {
            let _ = std::fs::remove_file(&tmp);
            rep.status(&format!("Mise à jour de {name} ignorée (incompatible avec les autres mods)"));
            continue;
        }
        std::fs::rename(&tmp, dir.join(&name))?;
        let old = path.file_name().and_then(|x| x.to_str()).unwrap_or("").to_owned();
        if old != name {
            let _ = std::fs::remove_file(path);
        }
        changelog.push(if old == name { name } else { format!("{old} -> {name}") });
    }
    Ok(changelog)
}

#[derive(Serialize)]
pub struct LocalFile {
    file: String,
    name: String,
    enabled: bool,
    size: u64,
}

pub fn local_files(gamedir: &Path, kind: &str) -> Vec<LocalFile> {
    let mut out: Vec<LocalFile> = std::fs::read_dir(gamedir.join(type_dir(kind))).into_iter().flatten().flatten().filter_map(|e| {
        let file = e.file_name().to_string_lossy().into_owned();
        let enabled = !file.ends_with(".disabled");
        let base = file.trim_end_matches(".disabled").to_owned();
        let ok = base.ends_with(".jar") || base.ends_with(".zip") || (kind != "mod" && e.path().is_dir());
        ok.then(|| LocalFile { size: e.metadata().map(|m| m.len()).unwrap_or(0), name: base, enabled, file })
    }).collect();
    out.sort_by_key(|f| f.name.to_lowercase());
    out
}

fn checked(dir: &Path, file: &str) -> Result<PathBuf> {
    if file.contains(['/', '\\']) || file.contains("..") {
        bail!("nom de fichier invalide");
    }
    Ok(dir.join(file))
}

pub fn toggle_file(gamedir: &Path, kind: &str, file: &str) -> Result<()> {
    let dir = gamedir.join(type_dir(kind));
    let p = checked(&dir, file)?;
    let to = match file.strip_suffix(".disabled") {
        Some(base) => dir.join(base),
        None => dir.join(format!("{file}.disabled")),
    };
    std::fs::rename(p, to)?;
    Ok(())
}

pub fn delete_file(gamedir: &Path, kind: &str, file: &str) -> Result<()> {
    let p = checked(&gamedir.join(type_dir(kind)), file)?;
    if p.is_dir() { std::fs::remove_dir_all(p)?; } else { std::fs::remove_file(p)?; }
    Ok(())
}

pub fn add_files(gamedir: &Path, kind: &str, files: &[PathBuf]) -> Result<usize> {
    let dir = gamedir.join(type_dir(kind));
    std::fs::create_dir_all(&dir)?;
    for f in files {
        if let Some(n) = f.file_name() {
            std::fs::copy(f, dir.join(n))?;
        }
    }
    Ok(files.len())
}

fn skin_meta_path() -> PathBuf { config::skins_dir().join("_skins.json") }

/// Méta partagée avec le mod SolvarixSync (skin équipé + modèle classique/mince de chaque skin) : `skins/_skins.json`.
pub fn skin_meta() -> Value {
    std::fs::read_to_string(skin_meta_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| json!({}))
}

pub fn skin_meta_set(file: &str, variant: &str) -> Result<()> {
    let mut m = skin_meta();
    if !m.is_object() { m = json!({}); }
    if !m["variants"].is_object() { m["variants"] = json!({}); }
    m["selected"] = json!(file);
    m["variants"][file] = json!(if variant == "slim" { "slim" } else { "classic" });
    std::fs::create_dir_all(config::skins_dir())?;
    std::fs::write(skin_meta_path(), serde_json::to_vec(&m)?)?;
    Ok(())
}

/// Enregistre un skin reçu en base64 (achat en boutique) sans le sélectionner.
pub fn skin_save_png(file: &str, data: &str, variant: &str) -> Result<()> {
    use base64::Engine;
    if file.is_empty() || file.len() > 80 || file.starts_with('_') || file.contains(['/', '\\']) || !file.ends_with(".png") { bail!("Nom de fichier invalide."); }
    let b = base64::engine::general_purpose::STANDARD.decode(data.trim_start_matches("data:image/png;base64,"))?;
    if b.len() < 100 || b.len() > 1024 * 1024 || b[..8] != [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a] { bail!("Skin PNG invalide."); }
    std::fs::create_dir_all(config::skins_dir())?;
    std::fs::write(config::skins_dir().join(file), b)?;
    let mut m = skin_meta();
    if !m.is_object() { m = json!({}); }
    if !m["variants"].is_object() { m["variants"] = json!({}); }
    m["variants"][file] = json!(if variant == "slim" { "slim" } else { "classic" });
    std::fs::write(skin_meta_path(), serde_json::to_vec(&m)?)?;
    Ok(())
}

/// PNG d'un skin du launcher en base64 (pour le partager au site) + son modèle (classic/slim).
pub fn skin_read_b64(file: &str) -> Result<(String, String)> {
    use base64::Engine;
    if file.is_empty() || file.starts_with('_') || file.contains(['/', '\\']) || !file.ends_with(".png") { bail!("Nom de fichier invalide."); }
    let b = std::fs::read(config::skins_dir().join(file))?;
    let variant = skin_meta()["variants"][file].as_str().unwrap_or("classic").to_owned();
    Ok((base64::engine::general_purpose::STANDARD.encode(b), variant))
}

pub fn skins_list() -> Vec<Value> {
    let meta = skin_meta();
    let selected = meta["selected"].as_str().unwrap_or("").to_owned();    let mut v: Vec<Value> = std::fs::read_dir(config::skins_dir()).into_iter().flatten().flatten().filter_map(|e| {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("png") { return None; }
        let data = std::fs::read(&p).ok()?;
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('_') { return None; }
        let variant = meta["variants"][name.as_str()].as_str().unwrap_or("classic").to_owned();
        Some(json!({"file": name, "variant": variant, "selected": name == selected, "data": format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(data))}))
    }).collect();
    v.sort_by(|a, b| a["file"].as_str().cmp(&b["file"].as_str()));
    v
}

pub fn skin_import(files: &[PathBuf]) -> Result<()> {
    std::fs::create_dir_all(config::skins_dir())?;
    for f in files {
        if let Some(n) = f.file_name() {
            std::fs::copy(f, config::skins_dir().join(n))?;
        }
    }
    Ok(())
}

fn cosmetic_file_id(id: &str) -> Result<&str> {
    if id.is_empty() || id.len() > 64 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        bail!("Identifiant de cosmétique Microsoft invalide.");
    }
    Ok(id)
}

async fn download_cosmetic(url: &str, expected_height: &[u32]) -> Result<Vec<u8>> {
    let url = reqwest::Url::parse(&url.replacen("http://textures.minecraft.net/", "https://textures.minecraft.net/", 1))?;
    if url.scheme() != "https" || url.host_str() != Some("textures.minecraft.net")
        || !url.username().is_empty() || url.password().is_some() || url.port().is_some()
    {
        bail!("Adresse de texture Microsoft invalide.");
    }
    let client = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build()?;
    let mut response = client.get(url).send().await?.error_for_status()?;
    if response.content_length().is_some_and(|n| n > 1024 * 1024) {
        bail!("La texture dépasse la taille autorisée.");
    }
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if data.len() + chunk.len() > 1024 * 1024 {
            bail!("La texture dépasse la taille autorisée.");
        }
        data.extend_from_slice(&chunk);
    }
    if data.len() < 24 || &data[..8] != b"\x89PNG\r\n\x1a\n" || &data[12..16] != b"IHDR" {
        bail!("La texture reçue n'est pas une image PNG valide.");
    }
    let (width, height) = (u32::from_be_bytes(data[16..20].try_into()?), u32::from_be_bytes(data[20..24].try_into()?));
    if width != 64 || !expected_height.contains(&height) {
        bail!("La texture reçue n'a pas les dimensions Minecraft attendues.");
    }
    Ok(data)
}

fn save_cosmetic(dir: &Path, file: &str, data: &[u8]) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".{file}.tmp"));
    std::fs::write(&tmp, data)?;
    if let Err(e) = std::fs::rename(&tmp, dir.join(file)) {
        let _ = std::fs::remove_file(tmp);
        return Err(e.into());
    }
    Ok(())
}

pub async fn import_microsoft_cosmetics(uuid: &str, skins: &[crate::auth::Cosmetic], capes: &[crate::auth::Cosmetic]) -> Result<Value> {
    if uuid.len() != 32 || !uuid.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("Identifiant de profil Minecraft invalide.");
    }

    let mut imported_skins = Vec::new();
    for (index, skin) in skins.iter().enumerate() {
        if skin.url.is_empty() { continue; }
        let file = format!("Microsoft-{uuid}-skin-{index}.png");
        let data = download_cosmetic(&skin.url, &[32, 64]).await?;
        save_cosmetic(&config::skins_dir(), &file, &data)?;
        imported_skins.push(json!({
            "file": file,
            "id": skin.id,
            "alias": if skin.variant.is_empty() { "Skin Microsoft" } else { &skin.variant },
            "active": skin.state == "ACTIVE",
        }));
    }

    let mut imported_capes = Vec::new();
    for cape in capes {
        if cape.url.is_empty() || cape.id.is_empty() { continue; }
        let id = cosmetic_file_id(&cape.id)?;
        let file = format!("Microsoft-{uuid}-cape-{id}.png");
        let data = download_cosmetic(&cape.url, &[32]).await?;
        save_cosmetic(&config::capes_dir(), &file, &data)?;
        let _ = std::fs::write(config::capes_dir().join(format!("{file}.alias")), if cape.alias.is_empty() { "Cape Minecraft" } else { &cape.alias });
        imported_capes.push(json!({
            "id": id,
            "file": file,
            "alias": if cape.alias.is_empty() { "Cape Minecraft" } else { &cape.alias },
            "active": cape.state == "ACTIVE",
        }));
    }
    Ok(json!({
        "skins": imported_skins,
        "capes": imported_capes,
        "active_cape": imported_capes.iter().find(|c| c["active"] == true).map(|c| c["id"].clone()),
    }))
}

pub fn capes_list(uuid: &str) -> Vec<Value> {
    let prefix = format!("Microsoft-{uuid}-cape-");
    let mut files: Vec<Value> = std::fs::read_dir(config::capes_dir()).into_iter().flatten().flatten().filter_map(|entry| {
        let file = entry.file_name().to_string_lossy().into_owned();
        let id = file.strip_prefix(&prefix)?.strip_suffix(".png")?;
        let data = std::fs::read(entry.path()).ok()?;
        let alias = std::fs::read_to_string(config::capes_dir().join(format!("{file}.alias"))).unwrap_or_default();
        Some(json!({
            "id": id,
            "alias": alias.trim(),
            "file": file,
            "data": format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(data)),
        }))
    }).collect();
    files.sort_by(|a, b| a["file"].as_str().cmp(&b["file"].as_str()));
    files
}

pub fn skin_remove(file: &str) -> Result<()> {
    std::fs::remove_file(checked(&config::skins_dir(), file)?)?;
    Ok(())
}

pub async fn skin_apply(token: &str, file: &str, variant: &str) -> Result<()> {
    let data = std::fs::read(checked(&config::skins_dir(), file)?)?;
    let form = reqwest::multipart::Form::new()
        .text("variant", if variant == "slim" { "slim" } else { "classic" })
        .part("file", reqwest::multipart::Part::bytes(data).file_name("skin.png").mime_str("image/png")?);
    let r = client().post("https://api.minecraftservices.com/minecraft/profile/skins").bearer_auth(token).multipart(form).send().await?;
    if !r.status().is_success() {
        let s = r.status();
        bail!("Refusé par Mojang ({s}) : {}", r.text().await.unwrap_or_default().chars().take(150).collect::<String>());
    }
    Ok(())
}

pub async fn cape_apply(token: &str, id: &str) -> Result<()> {
    let id = cosmetic_file_id(id)?;
    let response = client().put("https://api.minecraftservices.com/minecraft/profile/capes/active")
        .bearer_auth(token).json(&json!({"capeId": id})).send().await?;
    if !response.status().is_success() {
        let status = response.status();
        bail!("Impossible d'appliquer cette cape ({status}) : {}", response.text().await.unwrap_or_default().chars().take(150).collect::<String>());
    }
    Ok(())
}

pub async fn cape_remove(token: &str) -> Result<()> {
    let response = client().delete("https://api.minecraftservices.com/minecraft/profile/capes/active").bearer_auth(token).send().await?;
    if !response.status().is_success() {
        let status = response.status();
        bail!("Impossible de retirer la cape ({status}) : {}", response.text().await.unwrap_or_default().chars().take(150).collect::<String>());
    }
    Ok(())
}

/// Importe une cape perso (.png, rapport 64x32 / 46x22 / 22x17 ou version HD) dans le dossier des capes.
pub fn custom_cape_import(src: &Path) -> Result<String> {
    let data = std::fs::read(src)?;
    if data.len() < 24 || &data[..8] != b"\x89PNG\r\n\x1a\n" { bail!("Image illisible."); }
    let (w, h) = (u32::from_be_bytes(data[16..20].try_into()?) as u64, u32::from_be_bytes(data[20..24].try_into()?) as u64);
    if !(w * 32 == h * 64 || w * 22 == h * 46 || w * 17 == h * 22) {
        bail!("Format de cape inattendu ({w}x{h}) : utilise 64x32, 46x22 ou 22x17 (ou leur version HD).");
    }
    let stem: String = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
        .chars().map(|c| if c.is_ascii_alphanumeric() || "_.-".contains(c) { c } else { '_' }).take(40).collect();
    let name = format!("{stem}.png");
    save_cosmetic(&config::capes_dir(), &name, &data)?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_game_mods_are_staged_per_instance_and_restored() {
        let root = std::env::temp_dir().join(format!("solvarix-mod-stage-{}", uuid::Uuid::new_v4().simple()));
        let game_mods = root.join("minecraft").join("mods");
        let instance_mods = root.join("instance").join("mods");
        std::fs::create_dir_all(&game_mods).unwrap();
        std::fs::create_dir_all(&instance_mods).unwrap();
        std::fs::write(game_mods.join("other-launcher.jar"), b"shared").unwrap();
        std::fs::write(instance_mods.join("enabled.jar"), b"enabled").unwrap();
        std::fs::write(instance_mods.join("disabled.jar.disabled"), b"disabled").unwrap();

        let stage = ModStage::prepare(&game_mods, &instance_mods).unwrap().unwrap();
        assert!(game_mods.join("enabled.jar").is_file());
        assert!(!game_mods.join("disabled.jar.disabled").exists());
        assert!(!game_mods.join("other-launcher.jar").exists());
        stage.restore().unwrap();

        assert!(game_mods.join("other-launcher.jar").is_file());
        assert!(!game_mods.join("enabled.jar").exists());
        assert!(instance_mods.join("enabled.jar").is_file());
        assert!(instance_mods.join("disabled.jar.disabled").is_file());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn shared_game_instances_get_distinct_mod_directories() {
        let config = Config::default();
        let first = Instance { name: "Survie".into(), ..Default::default() };
        let second = Instance { name: "Créatif".into(), ..Default::default() };
        let first_dir = instance_mods_dir(&config, &first);
        let second_dir = instance_mods_dir(&config, &second);
        assert_ne!(first_dir, second_dir);
        assert_eq!(first_dir, config::instances_dir().join("Survie").join("mods"));
    }

    #[test]
    fn toggling_a_mod_only_changes_the_selected_instance() {
        let root = std::env::temp_dir().join(format!("solvarix-instance-mods-{}", uuid::Uuid::new_v4().simple()));
        let first = root.join("first");
        let second = root.join("second");
        std::fs::create_dir_all(first.join("mods")).unwrap();
        std::fs::create_dir_all(second.join("mods")).unwrap();
        std::fs::write(first.join("mods").join("example.jar"), b"first").unwrap();
        std::fs::write(second.join("mods").join("example.jar"), b"second").unwrap();

        toggle_file(&first, "mod", "example.jar").unwrap();
        assert!(first.join("mods").join("example.jar.disabled").is_file());
        assert!(second.join("mods").join("example.jar").is_file());
        assert!(!second.join("mods").join("example.jar.disabled").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn interrupted_stage_restores_backup_without_deleting_unbacked_mods() {
        let root = std::env::temp_dir().join(format!("solvarix-mod-recovery-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(root.join("mods")).unwrap();
        std::fs::create_dir_all(root.join("mods.solvarix-backup")).unwrap();
        std::fs::write(root.join("mods").join("instance.jar"), b"staged").unwrap();
        std::fs::write(root.join("mods.solvarix-backup").join("shared.jar"), b"shared").unwrap();
        std::fs::write(root.join(".solvarix-mod-stage.json"), br#"{"pid":4294967295}"#).unwrap();

        recover_mod_stage_at(&root).unwrap();
        assert!(root.join("mods").join("shared.jar").is_file());
        assert!(!root.join("mods").join("instance.jar").exists());
        assert!(!root.join("mods.solvarix-backup").exists());
        assert!(!root.join(".solvarix-mod-stage.json").exists());
        std::fs::remove_dir_all(&root).unwrap();

        let root = std::env::temp_dir().join(format!("solvarix-mod-marker-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(root.join("mods")).unwrap();
        std::fs::write(root.join("mods").join("preserve.jar"), b"preserve").unwrap();
        std::fs::write(root.join(".solvarix-mod-stage.json"), b"{}").unwrap();
        recover_mod_stage_at(&root).unwrap();
        assert!(root.join("mods").join("preserve.jar").is_file());
        assert!(!root.join(".solvarix-mod-stage.json").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}

fn zip_dir(src: &Path, dst: &Path) -> Result<()> {
    let f = std::fs::File::create(dst)?;
    let mut z = zip::ZipWriter::new(f);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut stack = vec![src.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d)?.flatten() {
            let p = e.path();
            let rel = p.strip_prefix(src)?.to_string_lossy().replace('\\', "/");
            if p.is_dir() {
                z.add_directory(format!("{rel}/"), opts)?;
                stack.push(p);
            } else if let Ok(data) = std::fs::read(&p) {
                // session.lock est verrouillé pendant que le jeu tourne : on l'ignore
                z.start_file(rel, opts)?;
                z.write_all(&data)?;
            }
        }
    }
    z.finish()?;
    Ok(())
}

/// Horodatage le plus récent parmi les fichiers du dossier (récursif)
fn newest_mtime(dir: &Path) -> std::time::SystemTime {
    let mut newest = std::time::SystemTime::UNIX_EPOCH;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if let Ok(m) = e.metadata().and_then(|m| m.modified()) {
                newest = newest.max(m);
            }
        }
    }
    newest
}

/// Zippe le dossier saves ; `keep` = nombre de copies à garder pour cette instance (0 = toutes).
/// Ignoré si aucun monde n'a changé depuis la dernière sauvegarde (évite de re-zipper à chaque lancement).
pub fn backup_worlds(inst_name: &str, gamedir: &Path, keep: usize) -> Result<Option<PathBuf>> {
    let src = gamedir.join("saves");
    if !src.is_dir() || std::fs::read_dir(&src)?.next().is_none() {
        return Ok(None);
    }
    let dir = config::backups_dir();
    std::fs::create_dir_all(&dir)?;
    let prefix: String = inst_name.chars().map(|c| if c.is_ascii_alphanumeric() || "_.-".contains(c) { c } else { '_' }).collect();
    let last_backup = std::fs::read_dir(&dir)?.flatten().map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&format!("{prefix}-")) && n.ends_with(".zip")))
        .filter_map(|p| p.metadata().and_then(|m| m.modified()).ok())
        .max();
    if let Some(last) = last_backup {
        if newest_mtime(&src) <= last {
            return Ok(None); // aucun monde modifié depuis la dernière sauvegarde
        }
    }
    let dst = dir.join(format!("{prefix}-{}.zip", chrono::Local::now().format("%Y%m%d-%H%M%S")));
    zip_dir(&src, &dst)?;
    if keep > 0 {
        let mut old: Vec<PathBuf> = std::fs::read_dir(&dir)?.flatten().map(|e| e.path())
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&format!("{prefix}-")) && n.ends_with(".zip")))
            .collect();
        old.sort();
        while old.len() > keep {
            let _ = std::fs::remove_file(old.remove(0));
        }
    }
    Ok(Some(dst))
}
