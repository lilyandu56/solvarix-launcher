//! CurseForge : recherche, installation (avec dépendances), empreintes murmur2 des fichiers installés, mises à jour.
//! Clé API : réglage « curseforge_key » (Paramètres), sinon la clé partagée reprise de la version Python.
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::config::{self, Config, Instance};
use crate::content::type_dir;
use crate::net::{client, download_all, Dl, Reporter};

/// Clé partagée de launcher.py (CF_DEFAULT_KEY) : utilisée seulement si l'utilisateur n'a pas mis la sienne
pub const CF_DEFAULT_KEY: &str = "$2a$10$4naS0AHg60Uh/fP2qdmZt.CVNOKCymrGdLuO3IK84bo82hopJ7Y2e";
const CF: &str = "https://api.curseforge.com/v1";
const GAME: u32 = 432;

pub fn key(cfg: &Config) -> String {
    cfg.extra.get("curseforge_key").and_then(Value::as_str).map(str::trim).filter(|k| !k.is_empty())
        .unwrap_or(CF_DEFAULT_KEY).to_owned()
}

pub fn class_id(kind: &str) -> u32 {
    match kind {
        "resourcepack" => 12,
        "shader" => 6552,
        _ => 6,
    }
}

pub fn loader_id(loader: &str) -> Option<u32> {
    match loader {
        "forge" => Some(1),
        "fabric" => Some(4),
        "quilt" => Some(5),
        "neoforge" => Some(6),
        _ => None,
    }
}

async fn check(r: reqwest::Response) -> Result<Value> {
    match r.status().as_u16() {
        429 => bail!("Limite de requêtes CurseForge atteinte : ajoute ta propre clé API gratuite dans Paramètres (console.curseforge.com)."),
        401 | 403 => bail!("Clé API CurseForge refusée (Paramètres)."),
        _ => Ok(r.error_for_status()?.json().await?),
    }
}

pub async fn get(path: &str, key: &str, query: &[(&str, String)]) -> Result<Value> {
    check(client().get(format!("{CF}{path}")).header("x-api-key", key).query(query).send().await?).await
}

pub async fn post(path: &str, key: &str, body: &Value) -> Result<Value> {
    check(client().post(format!("{CF}{path}")).header("x-api-key", key).json(body).send().await?).await
}

fn hit(m: &Value) -> Value {
    json!({
        "src": "cf", "project_id": m["id"], "slug": m["slug"], "title": m["name"],
        "author": m.pointer("/authors/0/name").and_then(Value::as_str).unwrap_or(""),
        "description": m["summary"].as_str().unwrap_or(""), "downloads": m["downloadCount"].as_f64().unwrap_or(0.0) as u64,
        "display_categories": m["categories"].as_array().into_iter().flatten().take(3).map(|c| c["name"].clone()).collect::<Vec<_>>(),
        "icon_url": m.pointer("/logo/thumbnailUrl").and_then(Value::as_str).unwrap_or(""),
        "upd": m["dateModified"], "cre": m["dateCreated"],
    })
}

/// Même forme de réponse que Modrinth ({hits, total_hits}) pour que l'interface les affiche pareil
pub async fn search(query: &str, kind: &str, inst: &Instance, offset: u32, key: &str) -> Result<Value> {
    if offset + 30 > 10_000 {
        return Ok(json!({"hits": [], "total_hits": 0})); // plafond de l'API
    }
    let mut q = vec![("gameId", GAME.to_string()), ("classId", class_id(kind).to_string()), ("searchFilter", query.to_owned()),
                     ("sortField", "2".into()), ("sortOrder", "desc".into()), ("pageSize", "30".into()), ("index", offset.to_string())];
    if !inst.mc_version.is_empty() {
        q.push(("gameVersion", inst.mc_version.clone()));
    }
    if let (true, Some(l)) = (kind == "mod", loader_id(&inst.loader)) {
        q.push(("modLoaderType", l.to_string()));
    }
    let j = get("/mods/search", key, &q).await?;
    let hits: Vec<Value> = j["data"].as_array().into_iter().flatten().map(hit).collect();
    let total = j.pointer("/pagination/totalCount").and_then(Value::as_u64).unwrap_or(hits.len() as u64).min(10_000);
    Ok(json!({"hits": hits, "total_hits": total}))
}

pub async fn by_slug(slug: &str, kind: &str, key: &str) -> Result<Value> {
    let q = [("gameId", GAME.to_string()), ("slug", slug.to_owned()), ("classId", class_id(kind).to_string())];
    let d = get("/mods/search", key, &q).await?;
    d["data"].get(0).cloned().ok_or_else(|| anyhow!("Mod CurseForge introuvable : {slug}"))
}

const TEAM_AUTHOR: &str = "bartaci";
/// Liste de secours : les mods connus, au cas où la recherche par auteur n'en renverrait pas un
const TEAM_SLUGS: [&str; 14] = ["companion-ai", "manhunt-bot-the-hunter-that-learns-you", "the-end-reborn", "reach-dial", "anvil-unbound",
    "last-durability", "void-star", "tempest-skies", "real-time-days", "pocket-creatures", "walk-to-generate",
    "brainrotcraft", "wanted", "villageria"];

type TeamCache = Mutex<Option<(std::time::Instant, Vec<Value>)>>;
fn team_cache() -> &'static TeamCache {
    static C: OnceLock<TeamCache> = OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
}

fn is_team_author(a: &Value, aid: u64) -> bool {
    (aid != 0 && a["id"].as_u64() == Some(aid)) || a["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(TEAM_AUTHOR))
}

/// Identifiant CurseForge du compte Bartaci, retrouvé via l'un des mods connus (0 si introuvable)
async fn team_author_id(key: &str) -> u64 {
    for slug in TEAM_SLUGS {
        if let Ok(m) = by_slug(slug, "mod", key).await {
            let id = m["authors"].as_array().into_iter().flatten()
                .find(|a| a["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(TEAM_AUTHOR)))
                .and_then(|a| a["id"].as_u64());
            if let Some(id) = id {
                return id;
            }
        }
    }
    0
}

/// Tous les mods publiés par le compte de Bartaci (les nouveaux sont détectés automatiquement), gardés 10 min en mémoire.
pub async fn team_hits(key: &str) -> Result<Vec<Value>> {
    let cached = {
        let g = team_cache().lock().unwrap();
        g.as_ref().filter(|(t, _)| t.elapsed().as_secs() < 600).map(|(_, v)| v.clone())
    };
    if let Some(v) = cached {
        return Ok(v);
    }
    let aid = team_author_id(key).await;
    let mut found: Vec<Value> = Vec::new();
    let mut last_err = None;
    if aid != 0 {
        for page in 0..8u32 {
            let q = [("gameId", GAME.to_string()), ("classId", class_id("mod").to_string()), ("authorId", aid.to_string()),
                     ("sortField", "2".into()), ("sortOrder", "desc".into()), ("pageSize", "50".into()), ("index", (page * 50).to_string())];
            match get("/mods/search", key, &q).await {
                Ok(j) => {
                    let data = j["data"].as_array().cloned().unwrap_or_default();
                    let n = data.len();
                    for m in data {
                        let mine = m["authors"].as_array().into_iter().flatten().any(|a| is_team_author(a, aid));
                        if mine && !found.iter().any(|f| f["id"] == m["id"]) {
                            found.push(m);
                        }
                    }
                    if n < 50 {
                        break;
                    }
                }
                Err(e) => {
                    last_err = Some(e);
                    break;
                }
            }
        }
    }
    for slug in TEAM_SLUGS {
        if !found.iter().any(|m| m["slug"].as_str() == Some(slug)) {
            match by_slug(slug, "mod", key).await {
                Ok(m) => found.push(m),
                Err(e) => last_err = last_err.or(Some(e)),
            }
        }
    }
    if found.is_empty() {
        return Err(last_err.unwrap_or_else(|| anyhow!("Aucun mod de l'équipe trouvé sur CurseForge.")));
    }
    found.sort_by_key(|m| std::cmp::Reverse(m["downloadCount"].as_f64().unwrap_or(0.0) as u64));
    let hits: Vec<Value> = found.iter().map(hit).collect();
    *team_cache().lock().unwrap() = Some((std::time::Instant::now(), hits.clone()));
    Ok(hits)
}

fn loader_label(loader: &str) -> Option<&'static str> {
    match loader {
        "fabric" | "legacyfabric" => Some("Fabric"),
        "quilt" => Some("Quilt"),
        "forge" => Some("Forge"),
        "neoforge" => Some("NeoForge"),
        _ => None,
    }
}

/// Ordre de préférence Fabric > Forge > NeoForge pour une instance solvarix
fn loader_rank(f: &Value) -> u8 {
    let gv: Vec<&str> = f["gameVersions"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if gv.contains(&"Fabric") { 0 } else if gv.contains(&"Forge") { 1 } else if gv.contains(&"NeoForge") { 2 } else { 3 }
}

/// Fichiers d'un projet compatibles avec l'instance, du plus récent au plus ancien (filtre de cf_install)
pub async fn compatible_files(pid: u64, kind: &str, inst: &Instance, key: &str) -> Result<Vec<Value>> {
    let mut q = vec![("gameVersion", inst.mc_version.clone()), ("pageSize", "30".to_owned())];
    if let (true, Some(l)) = (kind == "mod", loader_id(&inst.loader)) {
        q.push(("modLoaderType", l.to_string()));
    }
    let files = get(&format!("/mods/{pid}/files"), key, &q).await?;
    let ld = if kind == "mod" { loader_label(&inst.loader) } else { None };
    let mut out: Vec<Value> = files["data"].as_array().cloned().unwrap_or_default().into_iter().filter(|f| {
        let gv: Vec<&str> = f["gameVersions"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        gv.contains(&inst.mc_version.as_str())
            && ld.is_none_or(|l| gv.contains(&l) || (inst.loader == "quilt" && gv.contains(&"Fabric")))
    }).collect();
    if inst.loader == "solvarix" { out.sort_by_key(loader_rank); }
    Ok(out)
}

fn file_dl(f: &Value, dir: &Path) -> Option<(String, Dl)> {
    let url = f["downloadUrl"].as_str().filter(|u| !u.is_empty())?;
    let name = f["fileName"].as_str()?.replace(['/', '\\'], "_");
    let sha1 = f["hashes"].as_array().into_iter().flatten().find(|h| h["algo"] == 1).and_then(|h| h["value"].as_str()).map(str::to_owned);
    Some((name.clone(), Dl::new(url, dir.join(&name), sha1, f["fileLength"].as_u64())))
}

/// Installe un projet CurseForge et ses dépendances obligatoires (relationType 3). Retourne les fichiers installés.
pub async fn install(pid: u64, kind: &str, inst: &Instance, gamedir: &Path, key: &str, rep: &Reporter) -> Result<Vec<String>> {
    let mut stack = vec![(pid, kind.to_owned())];
    let mut seen = HashSet::new();
    let mut installed = Vec::new();
    while let Some((p, k)) = stack.pop() {
        if !seen.insert(p) {
            continue;
        }
        let res = async {
            let files = compatible_files(p, &k, inst, key).await?;
            let f = files.first().ok_or_else(|| anyhow!("Aucune version compatible avec {} / {}", inst.mc_version, inst.loader))?.clone();
            let Some((name, dl)) = file_dl(&f, &gamedir.join(type_dir(&k))) else {
                let page = get(&format!("/mods/{p}"), key, &[]).await.ok()
                    .and_then(|m| m.pointer("/data/links/websiteUrl").and_then(Value::as_str).map(str::to_owned)).unwrap_or_default();
                bail!("L'auteur interdit le téléchargement hors de CurseForge : {page}");
            };
            rep.status(&format!("Téléchargement de {name}..."));
            download_all(vec![dl], rep, &name).await?;
            Ok((name, f))
        }.await;
        match res {
            Ok((name, f)) => {
                installed.push(name);
                for d in f["dependencies"].as_array().into_iter().flatten() {
                    if d["relationType"] == 3 {
                        if let Some(id) = d["modId"].as_u64() {
                            stack.push((id, "mod".into()));
                        }
                    }
                }
            }
            Err(e) if p != pid => rep.log(&format!("Dépendance ignorée : {e}")),
            Err(e) => return Err(e),
        }
    }
    Ok(installed)
}

/// MurmurHash2 (graine 1) des octets sans espaces / tabulations / retours à la ligne
pub fn murmur2(data: &[u8]) -> u32 {
    const M: u32 = 0x5bd1_e995;
    let d: Vec<u8> = data.iter().copied().filter(|b| !matches!(b, b'\t' | b'\n' | b'\r' | b' ')).collect();
    let mut h: u32 = 1 ^ d.len() as u32;
    let mut chunks = d.chunks_exact(4);
    for c in &mut chunks {
        let mut k = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        k = k.wrapping_mul(M);
        k ^= k >> 24;
        k = k.wrapping_mul(M);
        h = h.wrapping_mul(M) ^ k;
    }
    let r = chunks.remainder();
    if r.len() == 3 { h ^= (r[2] as u32) << 16; }
    if r.len() >= 2 { h ^= (r[1] as u32) << 8; }
    if !r.is_empty() {
        h ^= r[0] as u32;
        h = h.wrapping_mul(M);
    }
    h ^= h >> 13;
    h = h.wrapping_mul(M);
    h ^ (h >> 15)
}

/// Cache des empreintes (cf_fp.json, même format que la version Python : "chemin|taille|mtime_ns" -> empreinte)
fn fp_cache() -> &'static Mutex<Option<HashMap<String, u32>>> {
    static C: OnceLock<Mutex<Option<HashMap<String, u32>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
}

pub fn mod_sig(p: &Path) -> String {
    match std::fs::metadata(p) {
        Ok(m) => {
            let ns = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
            format!("{}|{}|{ns}", p.display(), m.len())
        }
        Err(_) => p.display().to_string(),
    }
}

/// Empreintes CurseForge de plusieurs fichiers (disque : à appeler hors du thread de l'interface)
pub fn fingerprints(paths: &[PathBuf]) -> HashMap<u32, PathBuf> {
    let file = config::root().join("cf_fp.json");
    let mut guard = fp_cache().lock().unwrap();
    let cache = guard.get_or_insert_with(|| {
        std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    });
    let mut out = HashMap::new();
    let mut dirty = false;
    for p in paths {
        let k = mod_sig(p);
        let fp = match cache.get(&k) {
            Some(v) => *v,
            None => {
                let Ok(data) = std::fs::read(p) else { continue };
                let v = murmur2(&data);
                cache.insert(k, v);
                dirty = true;
                v
            }
        };
        out.insert(fp, p.clone());
    }
    if dirty {
        let _ = std::fs::write(&file, serde_json::to_vec(&*cache).unwrap_or_default());
    }
    out
}

async fn fingerprints_async(paths: Vec<PathBuf>) -> HashMap<u32, PathBuf> {
    tokio::task::spawn_blocking(move || fingerprints(&paths)).await.unwrap_or_default()
}

/// Correspondances exactes CurseForge : empreinte -> {id, file, latestFiles}
pub async fn exact_matches(fps: &[u32], key: &str) -> Result<Vec<Value>> {
    if fps.is_empty() {
        return Ok(vec![]);
    }
    let r = post(&format!("/fingerprints/{GAME}"), key, &json!({"fingerprints": fps})).await?;
    Ok(r.pointer("/data/exactMatches").and_then(Value::as_array).cloned().unwrap_or_default())
}

/// Fichiers reconnus par CurseForge : chemin -> {title, icon, version, src, id}
pub async fn installed_info(paths: Vec<PathBuf>, key: &str) -> Result<HashMap<PathBuf, Value>> {
    let fp = fingerprints_async(paths).await;
    let ms = exact_matches(&fp.keys().copied().collect::<Vec<_>>(), key).await?;
    let by: HashMap<u64, PathBuf> = ms.iter().filter_map(|m| {
        let path = fp.get(&(m.pointer("/file/fileFingerprint")?.as_u64()? as u32))?;
        Some((m.pointer("/file/modId")?.as_u64()?, path.clone()))
    }).collect();
    let mut out = HashMap::new();
    if by.is_empty() {
        return Ok(out);
    }
    let mods = post("/mods", key, &json!({"modIds": by.keys().collect::<Vec<_>>()})).await?;
    for m in mods["data"].as_array().into_iter().flatten() {
        if let Some(p) = m["id"].as_u64().and_then(|id| by.get(&id)) {
            out.insert(p.clone(), json!({
                "title": m["name"], "icon": m.pointer("/logo/thumbnailUrl").and_then(Value::as_str).unwrap_or(""),
                "version": "", "src": "cf", "id": m["id"],
            }));
        }
    }
    Ok(out)
}

fn date19(v: &Value) -> String {
    v.as_str().unwrap_or("").chars().take(19).collect()
}

/// Met à jour les fichiers d'un dossier reconnus par CurseForge (uniquement vers un fichier plus récent)
pub async fn update_all(kind: &str, inst: &Instance, gamedir: &Path, key: &str, rep: &Reporter) -> Result<usize> {
    let dir = gamedir.join(type_dir(kind));
    let paths: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.is_file() && matches!(p.extension().and_then(|x| x.to_str()), Some("jar" | "zip"))).collect();
    if paths.is_empty() {
        return Ok(0);
    }
    rep.status("Recherche des mises à jour (CurseForge)...");
    let fp = fingerprints_async(paths).await;
    let ms = exact_matches(&fp.keys().copied().collect::<Vec<_>>(), key).await?;
    let mut n = 0;
    for m in ms {
        let (Some(cur_fp), Some(pid)) = (m.pointer("/file/fileFingerprint").and_then(Value::as_u64), m.pointer("/file/modId").and_then(Value::as_u64)) else { continue };
        let Some(path) = fp.get(&(cur_fp as u32)) else { continue };
        let Ok(files) = compatible_files(pid, kind, inst, key).await else { continue };
        let Some(best) = files.iter().find(|f| f["releaseType"] == 1).or(files.first()) else { continue };
        if best["fileFingerprint"].as_u64() == Some(cur_fp) || date19(&best["fileDate"]) <= date19(&m["file"]["fileDate"]) {
            continue;
        }
        let stage = dir.join(".upd-cf");
        let Some((name, dl)) = file_dl(best, &stage) else { continue };
        rep.status(&format!("Mise à jour de {name}..."));
        std::fs::create_dir_all(&stage)?;
        download_all(vec![dl], rep, &name).await?;
        let tmp = stage.join(&name);
        if kind == "mod" && !crate::content::update_compatible(&tmp, &dir, path) {
            let _ = std::fs::remove_file(&tmp);
            let _ = std::fs::remove_dir(&stage);
            rep.status(&format!("Mise à jour de {name} ignorée (incompatible avec les autres mods)"));
            continue;
        }
        std::fs::rename(&tmp, dir.join(&name))?;
        let _ = std::fs::remove_dir(&stage);
        if path.file_name().and_then(|x| x.to_str()) != Some(name.as_str()) {
            let _ = std::fs::remove_file(path);
        }
        n += 1;
    }
    Ok(n)
}
