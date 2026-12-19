//! Outils mods (port de solvarix_mods.py) : synchronisation des mods avec la version de Minecraft au lancement
//! (mise à jour / désactivation / réactivation, dépendances, mods_state.json), filet de sécurité après un crash
//! de Fabric, lecture d'URL Modrinth / CurseForge, fiche détaillée d'un mod, vérification d'un .jar.
use anyhow::{anyhow, bail, Result};
use md5::{Digest, Md5};
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter, Listener, State};

use crate::config::{self, Config, Instance};
use crate::content::{self, type_dir};
use crate::curseforge as cf;
use crate::net::{self, client, download_all, Dl, Reporter};
use crate::{err, AppState, Res};

const MR: &str = "https://api.modrinth.com/v2";

pub fn loaders_for(loader: &str) -> Vec<&'static str> {
    match loader {
        "fabric" => vec!["fabric"],
        "quilt" => vec!["quilt", "fabric"],
        "forge" => vec!["forge"],
        "neoforge" => vec!["neoforge"],
        "legacyfabric" => vec!["legacy-fabric"],
        _ => vec![],
    }
}

pub fn state_file(inst: &Instance) -> PathBuf {
    config::instances_dir().join(config::safe_name(&inst.name)).join("mods_state.json")
}

/// {"kind": "mr"|"cf", "type", "slug"} ou {"kind": "jar", "url"} ; None si l'adresse n'est pas reconnue
pub fn parse_url(text: &str) -> Option<Value> {
    let mut t = text.trim().trim_matches('"').to_owned();
    if t.is_empty() {
        return None;
    }
    let low = t.to_lowercase();
    if !(low.starts_with("http://") || low.starts_with("https://")) {
        if !t.contains('.') && t.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c)) {
            return Some(json!({"kind": "mr", "type": "mod", "slug": t}));
        }
        t = format!("https://{t}");
    }
    let u = reqwest::Url::parse(&t).ok()?;
    let host = u.host_str().unwrap_or("").to_lowercase().replace("www.", "");
    let parts: Vec<&str> = u.path().split('/').filter(|p| !p.is_empty()).collect();
    let cf_path = |p: &str| match p {
        "mc-mods" => Some("mod"),
        "texture-packs" => Some("resourcepack"),
        "shaders" => Some("shader"),
        _ => None,
    };
    if host == "modrinth.com" && parts.len() >= 2 && ["mod", "resourcepack", "shader", "plugin", "datapack", "modpack"].contains(&parts[0]) {
        let typ = if ["mod", "resourcepack", "shader"].contains(&parts[0]) { parts[0] } else { "mod" };
        return Some(json!({"kind": "mr", "type": typ, "slug": parts[1]}));
    }
    if host.ends_with("curseforge.com") {
        if parts.len() >= 3 && parts[0] == "minecraft" {
            if let Some(k) = cf_path(parts[1]) {
                return Some(json!({"kind": "cf", "type": k, "slug": parts[2]}));
            }
        }
        if parts.len() >= 2 {
            if let Some(k) = cf_path(parts[0]) {
                return Some(json!({"kind": "cf", "type": k, "slug": parts[1]}));
            }
        }
    }
    let path = u.path().to_lowercase();
    if path.ends_with(".jar") || path.ends_with(".zip") || ["cdn.modrinth.com", "mediafilez.forgecdn.net", "edge.forgecdn.net"].iter().any(|h| host.contains(h)) {
        return Some(json!({"kind": "jar", "url": t}));
    }
    None
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let hexv = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hexv(b[i + 1]), hexv(b[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Installe depuis une URL Modrinth / CurseForge / lien direct .jar. Retourne les fichiers installés.
pub async fn install_from_url(text: &str, kind: &str, inst: &Instance, gamedir: &Path, key: &str, rep: &Reporter) -> Result<Vec<String>> {
    let p = parse_url(text).ok_or_else(|| anyhow!("URL non reconnue (Modrinth, CurseForge ou lien .jar)."))?;
    let typ = p["type"].as_str().unwrap_or("mod");
    match p["kind"].as_str() {
        Some("mr") => content::mr_install(p["slug"].as_str().unwrap_or(""), typ, inst, gamedir, rep).await,
        Some("cf") => {
            let m = cf::by_slug(p["slug"].as_str().unwrap_or(""), typ, key).await?;
            cf::install(m["id"].as_u64().unwrap_or(0), typ, inst, gamedir, key, rep).await
        }
        _ => {
            let url = p["url"].as_str().unwrap_or("");
            let seg = reqwest::Url::parse(url).ok().and_then(|u| u.path_segments().and_then(|mut s| s.next_back().map(str::to_owned))).unwrap_or_default();
            let mut name = percent_decode(&seg).replace(['/', '\\'], "_");
            if name.is_empty() || name.contains("..") {
                name = "mod.jar".into();
            }
            let is_jar = name.to_lowercase().ends_with(".jar");
            let dir = gamedir.join(if is_jar || kind == "mod" { "mods" } else { type_dir(kind) });
            rep.status(&format!("Téléchargement de {name}..."));
            let dest = dir.join(&name);
            download_all(vec![Dl::new(url, dest.clone(), None, None)], rep, &name).await?;
            if is_jar {
                let e = jar_matches(&dest, inst);
                if !e.is_empty() {
                    let _ = std::fs::remove_file(&dest);
                    bail!(e);
                }
            }
            Ok(vec![name])
        }
    }
}

/// "1.20.4-rc1" -> [1, 20, 4] (comme la regex ^(\d+(?:\.\d+)*) de solvarix_mods.py)
fn ver(s: &str) -> Option<Vec<u64>> {
    let mut rest = s.trim();
    let mut out = Vec::new();
    loop {
        let n = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        if n == 0 {
            break;
        }
        out.push(rest[..n].parse().ok()?);
        rest = &rest[n..];
        match rest.strip_prefix('.') {
            Some(r) if r.starts_with(|c: char| c.is_ascii_digit()) => rest = r,
            _ => break,
        }
    }
    (!out.is_empty()).then_some(out)
}

fn cmp(a: &[u64], b: &[u64]) -> std::cmp::Ordering {
    let n = a.len().max(b.len());
    (0..n).map(|i| a.get(i).unwrap_or(&0).cmp(b.get(i).unwrap_or(&0))).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal)
}

fn prefix_eq(cur: &[u64], tv: &[u64], n: usize) -> bool {
    cur[..n.min(cur.len())] == tv[..n.min(tv.len())]
}

/// Contrainte de version au format Fabric (">=1.20 <1.21", "1.20.x", ["~1.19", "1.20"]...) : Some(true/false), None = indéterminé
pub fn fabric_ok(constraint: &Value, mc: &str) -> Option<bool> {
    use std::cmp::Ordering::*;
    let cur = ver(mc)?;
    let alts: Vec<String> = match constraint {
        Value::Array(a) => a.iter().map(|x| x.as_str().map(str::to_owned).unwrap_or_else(|| x.to_string())).collect(),
        Value::String(s) => vec![s.clone()],
        other => vec![other.to_string()],
    };
    let mut res = None;
    for c in alts {
        let c = c.trim();
        if c.is_empty() || c == "*" {
            return Some(true);
        }
        let mut ok = true;
        for p in c.split_whitespace() {
            let op = [">=", "<=", ">", "<", "=", "~", "^"].into_iter().find(|o| p.starts_with(o)).unwrap_or("");
            let v = p[op.len()..].trim();
            let op = if op.is_empty() { "=" } else { op };
            if v.to_lowercase().contains('x') || v.contains('*') {
                let head = v.split(".x").next().unwrap_or(v).split(".X").next().unwrap_or(v).split(".*").next().unwrap_or(v);
                let base = ver(head).unwrap_or_default();
                if cur.len() < base.len() || cur[..base.len()] != base[..] {
                    ok = false;
                }
                continue;
            }
            let tv = ver(v)?;
            let k = cmp(&cur, &tv);
            ok &= match op {
                ">=" => k != Less,
                ">" => k == Greater,
                "<=" => k != Greater,
                "<" => k == Less,
                "=" => cur.len() >= tv.len() && cur[..tv.len()] == tv[..],
                "~" => prefix_eq(&cur, &tv, 2) && k != Less,
                _ => prefix_eq(&cur, &tv, 1) && k != Less, // ^
            };
        }
        if ok {
            return Some(true);
        }
        res = Some(false);
    }
    res
}

/// JSON des métadonnées d'un mod ; tolère les caractères de contrôle comme json.loads(strict=False)
fn zip_json(z: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<Value> {
    let mut e = z.by_name(name).ok()?;
    let mut buf = Vec::new();
    e.read_to_end(&mut buf).ok()?;
    let s = String::from_utf8_lossy(&buf);
    let s = s.trim_start_matches('\u{feff}');
    serde_json::from_str(s).ok().or_else(|| serde_json::from_str(&s.replace(|c: char| c.is_control(), " ")).ok())
}

fn open_zip(p: &Path) -> Option<zip::ZipArchive<std::fs::File>> {
    zip::ZipArchive::new(std::fs::File::open(p).ok()?).ok()
}

/// Lit fabric.mod.json / quilt.mod.json : compatible avec `mc` ? (None = rien de lisible)
pub fn jar_mc_constraint(path: &Path, mc: &str) -> Option<bool> {
    let mut z = open_zip(path)?;
    if let Some(d) = zip_json(&mut z, "fabric.mod.json") {
        return d.pointer("/depends/minecraft").and_then(|c| fabric_ok(c, mc));
    }
    if let Some(d) = zip_json(&mut z, "quilt.mod.json") {
        for dep in d.pointer("/quilt_loader/depends").and_then(Value::as_array).into_iter().flatten() {
            if dep["id"] == "minecraft" {
                return fabric_ok(dep.get("versions").unwrap_or(&json!("*")), mc);
            }
        }
    }
    None
}

/// "" si le .jar convient à la version et au loader de l'instance, sinon le message d'erreur
pub fn jar_matches(path: &Path, inst: &Instance) -> String {
    let Some(z) = open_zip(path) else { return String::new() };
    let names: HashSet<&str> = z.file_names().collect();
    let fab = names.contains("fabric.mod.json");
    let qui = names.contains("quilt.mod.json");
    let forge = names.contains("META-INF/mods.toml") || names.contains("mcmod.info");
    let neo = names.contains("META-INF/neoforge.mods.toml");
    let ok = match inst.loader.as_str() {
        "fabric" | "legacyfabric" => fab,
        "quilt" => qui || fab,
        "forge" => forge,
        "neoforge" => neo || (forge && !fab),
        _ => true,
    };
    if !ok && (fab || qui || forge || neo) {
        return format!("Ce mod n'est pas fait pour ton loader ({}).", inst.loader);
    }
    if jar_mc_constraint(path, &inst.mc_version) == Some(false) {
        return format!("Ce mod n'est pas compatible avec Minecraft {}.", inst.mc_version);
    }
    String::new()
}

#[derive(Serialize, Default, Debug)]
pub struct Report {
    pub updated: Vec<String>,
    pub disabled: Vec<String>,
    pub enabled: Vec<String>,
    pub deps: Vec<String>,
    pub unknown: Vec<String>,
    pub errors: Vec<String>,
    pub checked: usize,
    pub skipped: bool,
    pub inactive: Vec<String>,
}

fn mod_files(d: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.is_file() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".jar") || n.ends_with(".jar.disabled")))
        .collect();
    v.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default());
    v
}

fn fname(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn signature(mc: &str, lds: &[&str], files: &[PathBuf]) -> String {
    let list: Vec<String> = files.iter().map(|f| format!("{}:{}", fname(f), std::fs::metadata(f).map(|m| m.len()).unwrap_or(0))).collect();
    hex::encode(Md5::digest(format!("v2|{mc}|{}|{}", lds.join(","), list.join(",")).as_bytes()))
}

fn now_ts() -> f64 {
    chrono::Utc::now().timestamp_millis() as f64 / 1000.0
}

fn read_state(file: &Path) -> Map<String, Value> {
    std::fs::read_to_string(file).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

fn write_state(file: &Path, st: &Map<String, Value>) {
    let _ = std::fs::write(file, serde_json::to_string_pretty(st).unwrap_or_default());
}

fn inactive(d: &Path, auto: &HashSet<String>) -> Vec<String> {
    let mut v: Vec<String> = auto.iter().filter(|n| d.join(n).exists()).filter_map(|n| n.strip_suffix(".disabled").map(str::to_owned)).collect();
    v.sort();
    v
}

struct Sync<'a> {
    d: &'a Path,
    auto: HashSet<String>,
    r: Report,
}

impl Sync<'_> {
    fn disable(&mut self, f: &Path) {
        let n = fname(f);
        if n.ends_with(".disabled") {
            return;
        }
        let to = self.d.join(format!("{n}.disabled"));
        match std::fs::rename(f, &to) {
            Ok(()) => { self.auto.insert(fname(&to)); self.r.disabled.push(n); }
            Err(e) => self.r.errors.push(format!("{n} : {e}")),
        }
    }

    fn enable(&mut self, f: &Path) -> PathBuf {
        let n = fname(f);
        let to = self.d.join(n.trim_end_matches(".disabled"));
        if to.exists() || !crate::compat::can_enable(f, self.d) {
            return f.to_path_buf();
        }
        match std::fs::rename(f, &to) {
            Ok(()) => { self.auto.remove(&n); self.r.enabled.push(fname(&to)); to }
            Err(e) => { self.r.errors.push(format!("{n} : {e}")); f.to_path_buf() }
        }
    }

    /// Remplace `f` par le fichier `name` téléchargé depuis `url`
    async fn update_with(&mut self, f: &Path, url: &str, name: &str, sha1: Option<String>, rep: &Reporter) -> Result<()> {
        let name = name.replace(['/', '\\'], "_");
        let dest = self.d.join(&name);
        rep.status(&format!("Mise à jour de {name}..."));
        let tmp = self.d.join(format!(".upd-{name}"));
        download_all(vec![Dl::new(url, tmp.clone(), sha1, None)], rep, &name).await?;
        if !crate::content::update_compatible(&tmp, self.d, f) {
            let _ = std::fs::remove_file(&tmp);
            anyhow::bail!("mise à jour ignorée : incompatible avec les autres mods");
        }
        if dest.exists() && dest != f {
            let _ = std::fs::remove_file(&dest);
        }
        std::fs::rename(&tmp, &dest)?;
        if f.exists() && f != dest {
            std::fs::remove_file(f)?;
        }
        self.auto.remove(&fname(f));
        self.r.updated.push(format!("{} -> {name}", fname(f).replace(".disabled", "")));
        Ok(())
    }
}

fn mr_compat(v: &Value, mc: &str, lds: &[&str]) -> bool {
    v["game_versions"].as_array().is_some_and(|g| g.iter().any(|x| x == mc))
        && (lds.is_empty() || v["loaders"].as_array().is_some_and(|l| l.iter().any(|x| lds.contains(&x.as_str().unwrap_or("")))))
}

fn primary(v: &Value) -> Option<&Value> {
    let files = v["files"].as_array()?;
    files.iter().find(|f| f["primary"] == true).or(files.first())
}

fn sha1_files(files: Vec<PathBuf>) -> Vec<(String, PathBuf)> {
    files.into_iter().filter_map(|f| net::sha1_file(&f).map(|h| (h, f))).collect()
}

/// Vérifie que chaque mod du dossier fonctionne avec la version de Minecraft de l'instance : met à jour si une
/// version compatible existe, sinon désactive (.disabled) ; réactive ceux que le launcher avait désactivés quand
/// ils redeviennent compatibles. Résultat mis en cache 6 h (mods_state.json, partagé avec la version Python).
pub async fn sync_mods(inst: &Instance, d: &Path, gamedir: &Path, key: &str, state: &Path, force: bool, rep: &Reporter) -> Report {
    let mut s = Sync { d, auto: HashSet::new(), r: Report::default() };
    if !d.exists() || !matches!(inst.loader.as_str(), "fabric" | "quilt" | "forge" | "neoforge" | "legacyfabric") {
        return s.r;
    }
    let (mc, lds) = (inst.mc_version.as_str(), loaders_for(&inst.loader));
    let files = mod_files(d);
    if files.is_empty() {
        return s.r;
    }
    let mut st = read_state(state);
    if !st.get(&inst.name).is_some_and(Value::is_object) {
        st.insert(inst.name.clone(), json!({"auto_disabled": [], "last": {}}));
    }
    // le dossier mods est partagé : la liste des mods désactivés par le launcher l'est aussi
    for e in st.values() {
        s.auto.extend(e["auto_disabled"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned));
    }
    let save = |st: &mut Map<String, Value>, auto: &HashSet<String>| {
        let mut v: Vec<&String> = auto.iter().collect();
        v.sort();
        for e in st.values_mut() {
            if e.is_object() {
                e["auto_disabled"] = json!(v);
            }
        }
    };
    let sig = signature(mc, &lds, &files);
    let last = &st[&inst.name]["last"];
    if !force && last["sig"].as_str() == Some(sig.as_str()) && now_ts() - last["ts"].as_f64().unwrap_or(0.0) < 600.0 {
        // contrôle local rapide (sans réseau), même si la vérification complète est en cache
        for f in &files {
            if fname(f).ends_with(".jar") && f.exists() && jar_mc_constraint(f, mc) == Some(false) {
                s.disable(f);
            }
        }
        for f in &files {
            if fname(f).ends_with(".jar.disabled") && s.auto.contains(&fname(f)) && f.exists() && jar_mc_constraint(f, mc) == Some(true) {
                s.enable(f);
            }
        }
        s.auto.retain(|n| d.join(n).exists());
        save(&mut st, &s.auto);
        write_state(state, &st);
        s.r.skipped = s.r.disabled.is_empty() && s.r.enabled.is_empty();
        s.r.inactive = inactive(d, &s.auto);
        return s.r;
    }
    rep.status("Vérification des mods...");
    let hs = tokio::task::spawn_blocking({ let f = files.clone(); move || sha1_files(f) }).await.unwrap_or_default();
    let hashes: Vec<&String> = hs.iter().map(|(h, _)| h).collect();
    let (vs, upd) = {
        let a = client().post(format!("{MR}/version_files")).json(&json!({"hashes": hashes, "algorithm": "sha1"})).send();
        let b = client().post(format!("{MR}/version_files/update"))
            .json(&json!({"hashes": hashes, "algorithm": "sha1", "loaders": lds, "game_versions": [mc]})).send();
        match tokio::join!(a, b) {
            (Ok(a), Ok(b)) => {
                let j = |r: reqwest::Response| async move { if r.status().is_success() { r.json::<Value>().await.unwrap_or(json!({})) } else { json!({}) } };
                (j(a).await, j(b).await)
            }
            (Err(e), _) | (_, Err(e)) => {
                s.r.errors.push(format!("Modrinth : {e}"));
                return s.r;
            }
        }
    };

    let mut unknown: Vec<(String, PathBuf)> = Vec::new();
    let mut proj_ids: HashSet<String> = HashSet::new();
    let mut deps: BTreeMap<String, String> = BTreeMap::new();
    let add_deps = |v: &Value, file: &str, deps: &mut BTreeMap<String, String>| {
        for dp in v["dependencies"].as_array().into_iter().flatten() {
            if let (true, Some(p)) = (dp["dependency_type"] == "required", dp["project_id"].as_str()) {
                deps.insert(p.to_owned(), file.to_owned());
            }
        }
    };
    for (h, f) in &hs {
        s.r.checked += 1;
        let n = fname(f);
        let dis = n.ends_with(".disabled");
        let Some(v) = vs.get(h).filter(|v| v.is_object()) else { unknown.push((h.clone(), f.clone())); continue };
        let nv = upd.get(h).filter(|v| v.is_object());
        if mr_compat(v, mc, &lds) {
            if !dis && jar_mc_constraint(f, mc) == Some(false) {
                s.disable(f);
                continue;
            }
            let cur = if dis && s.auto.contains(&n) { s.enable(f) } else { f.clone() };
            if fname(&cur).ends_with(".disabled") {
                continue;
            }
            // version plus récente compatible : on met à jour à chaque lancement, jamais en arrière
            let newer = nv.filter(|nv| crate::content::keeps_channel(v, nv) && nv["id"] != v["id"] && nv["date_published"].as_str() > v["date_published"].as_str() && mr_compat(nv, mc, &lds));
            if let Some((nv, fl)) = newer.and_then(|nv| primary(nv).map(|fl| (nv, fl))) {
                let (url, name) = (fl["url"].as_str().unwrap_or(""), fl["filename"].as_str().unwrap_or(""));
                match s.update_with(&cur, url, name, fl["hashes"]["sha1"].as_str().map(str::to_owned), rep).await {
                    Ok(()) => {
                        proj_ids.extend(nv["project_id"].as_str().map(str::to_owned));
                        add_deps(nv, name, &mut deps);
                        continue;
                    }
                    Err(e) => s.r.errors.push(format!("{n} : {e}")),
                }
            }
            proj_ids.extend(v["project_id"].as_str().map(str::to_owned));
            add_deps(v, &fname(&cur), &mut deps);
        } else if let Some(nv) = nv.filter(|nv| mr_compat(nv, mc, &lds)) {
            if dis && !s.auto.contains(&n) {
                continue; // désactivé par l'utilisateur : on n'y touche pas
            }
            let Some(fl) = primary(nv) else { continue };
            let (url, name) = (fl["url"].as_str().unwrap_or(""), fl["filename"].as_str().unwrap_or(""));
            if let Err(e) = s.update_with(f, url, name, fl["hashes"]["sha1"].as_str().map(str::to_owned), rep).await {
                s.r.errors.push(format!("{n} : {e}"));
                continue;
            }
            proj_ids.extend(nv["project_id"].as_str().map(str::to_owned));
            add_deps(nv, name, &mut deps);
        } else if !dis {
            s.disable(f);
        }
    }

    // mods inconnus de Modrinth : CurseForge (empreinte) puis métadonnées du jar
    let mut cf_done: HashSet<String> = HashSet::new();
    if !unknown.is_empty() && !key.is_empty() {
        let res: Result<()> = async {
            let paths: Vec<PathBuf> = unknown.iter().map(|(_, f)| f.clone()).collect();
            let fp = tokio::task::spawn_blocking(move || cf::fingerprints(&paths)).await.unwrap_or_default();
            let by_path: HashMap<&PathBuf, &String> = unknown.iter().map(|(h, f)| (f, h)).collect();
            for m in cf::exact_matches(&fp.keys().copied().collect::<Vec<_>>(), key).await? {
                let Some(f) = m.pointer("/file/fileFingerprint").and_then(Value::as_u64).and_then(|x| fp.get(&(x as u32))) else { continue };
                let Some(h) = by_path.get(f) else { continue };
                let n = fname(f);
                let dis = n.ends_with(".disabled");
                cf_done.insert((*h).clone());
                if m.pointer("/file/gameVersions").and_then(Value::as_array).is_some_and(|g| g.iter().any(|x| x == mc)) {
                    if dis && s.auto.contains(&n) {
                        s.enable(f);
                    }
                    continue;
                }
                let mut q = vec![("gameVersion", mc.to_owned()), ("pageSize", "5".to_owned())];
                if let Some(c) = cf::loader_id(&inst.loader) {
                    q.push(("modLoaderType", c.to_string()));
                }
                let pid = m.pointer("/file/modId").and_then(Value::as_u64).unwrap_or(0);
                let nf = cf::get(&format!("/mods/{pid}/files"), key, &q).await?;
                let nf: Vec<&Value> = nf["data"].as_array().into_iter().flatten().filter(|x| x["downloadUrl"].as_str().is_some_and(|u| !u.is_empty())).collect();
                if let (Some(x), false) = (nf.first(), dis && !s.auto.contains(&n)) {
                    let (url, name) = (x["downloadUrl"].as_str().unwrap_or(""), x["fileName"].as_str().unwrap_or("mod.jar"));
                    s.update_with(f, url, name, None, rep).await?;
                } else if !dis {
                    s.disable(f);
                }
            }
            Ok(())
        }.await;
        if let Err(e) = res {
            s.r.errors.push(format!("CurseForge : {e}"));
        }
    }
    for (h, f) in &unknown {
        if cf_done.contains(h) || !f.exists() {
            continue;
        }
        let n = fname(f);
        let dis = n.ends_with(".disabled");
        match jar_mc_constraint(f, mc) {
            Some(false) if !dis => s.disable(f),
            Some(true) if dis && s.auto.contains(&n) => { s.enable(f); }
            None => s.r.unknown.push(n.replace(".disabled", "")),
            _ => {}
        }
    }
    // dépendances obligatoires manquantes
    for p in deps.keys().filter(|p| !proj_ids.contains(*p)) {
        match content::mr_install(p, "mod", inst, gamedir, rep).await {
            Ok(fs) => s.r.deps.extend(fs),
            Err(e) => s.r.errors.push(format!("dépendance {p} : {e}")),
        }
    }
    s.auto.retain(|n| d.join(n).exists());
    save(&mut st, &s.auto);
    s.r.inactive = inactive(d, &s.auto);
    st[&inst.name]["last"] = json!({"sig": signature(mc, &lds, &mod_files(d)), "ts": now_ts()});
    write_state(state, &st);
    s.r
}

pub fn report_text(r: &Report) -> String {
    if r.skipped {
        return "Mods déjà vérifiés pour cette version.".into();
    }
    let mut l = Vec::new();
    for (v, lbl) in [(&r.updated, "mis à jour"), (&r.disabled, "désactivé(s) (incompatibles)"), (&r.enabled, "réactivé(s)"), (&r.deps, "dépendance(s) installée(s)")] {
        if !v.is_empty() {
            l.push(format!("{} mod(s) {lbl} :\n   {}", v.len(), v.join("\n   ")));
        }
    }
    if !r.unknown.is_empty() {
        l.push(format!("{} mod(s) non vérifiables (laissés tels quels)", r.unknown.len()));
    }
    if !r.errors.is_empty() {
        l.push(format!("Erreurs :\n   {}", r.errors.iter().take(8).cloned().collect::<Vec<_>>().join("\n   ")));
    }
    if l.is_empty() { "Tous les mods sont compatibles.".into() } else { l.join("\n") }
}

/// Identifiants des mods mis en cause par le message « Incompatible mods found » de Fabric Loader
pub fn crash_ids(log: &str) -> HashSet<String> {
    let mut ids = HashSet::new();
    if !["Incompatible mods found", "Mod resolution failed", "incompatible mod set"].iter().any(|m| log.contains(m)) {
        return ids;
    }
    // "<préfixe>'Nom' (id)" : renvoie (id, reste du texte)
    fn quoted_id<'a>(s: &'a str) -> Option<(&'a str, &'a str)> {
        let (_, rest) = s.split_once('\'')?;
        let rest = rest.strip_prefix(" (")?;
        let (id, rest) = rest.split_once(')')?;
        (!id.is_empty()).then_some((id, rest))
    }
    for (i, _) in log.match_indices("Replace mod '") {
        if let Some((id, _)) = quoted_id(&log[i + "Replace mod '".len()..]) {
            ids.insert(id.to_owned());
        }
    }
    for (i, _) in log.match_indices("Mod '") {
        let Some((id, rest)) = quoted_id(&log[i + "Mod '".len()..]) else { continue };
        let Some(rest) = rest.strip_prefix(' ') else { continue };
        let vlen = rest.find(|c: char| !(c.is_ascii_alphanumeric() || "._+-".contains(c))).unwrap_or(rest.len());
        if vlen > 0 && rest[vlen..].starts_with(" requires") {
            ids.insert(id.to_owned());
        }
    }
    for x in ["minecraft", "fabricloader", "java", "fabric-api", "fabric"] {
        ids.remove(x);
    }
    ids
}

fn jar_id(p: &Path) -> Option<String> {
    let mut z = open_zip(p)?;
    if let Some(d) = zip_json(&mut z, "fabric.mod.json") {
        return d["id"].as_str().map(str::to_owned);
    }
    zip_json(&mut z, "quilt.mod.json").and_then(|d| d.pointer("/quilt_loader/id").and_then(Value::as_str).map(str::to_owned))
}

/// Désactive les mods cités par l'erreur de Fabric et renvoie les fichiers désactivés (vide si rien à faire)
pub fn disable_from_crash(d: &Path, log: &str, inst: &Instance, state: &Path) -> Vec<String> {
    let ids = crash_ids(log);
    if ids.is_empty() || !d.exists() {
        return vec![];
    }
    let mut done = Vec::new();
    for f in mod_files(d).iter().filter(|f| fname(f).ends_with(".jar")) {
        if jar_id(f).is_some_and(|id| ids.contains(&id)) && std::fs::rename(f, d.join(format!("{}.disabled", fname(f)))).is_ok() {
            done.push(fname(f));
        }
    }
    if !done.is_empty() {
        remember_disabled(state, inst, &done);
    }
    done
}

/// Note les mods désactivés par le launcher (réactivables quand ils redeviennent compatibles)
fn remember_disabled(state: &Path, inst: &Instance, done: &[String]) {
        let mut st = read_state(state);
        let me = st.entry(inst.name.clone()).or_insert_with(|| json!({"auto_disabled": [], "last": {}}));
        if !me.is_object() {
            *me = json!({});
        }
        let mut set: Vec<String> = me["auto_disabled"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
        set.extend(done.iter().map(|x| format!("{x}.disabled")));
        set.sort();
        set.dedup();
        me["auto_disabled"] = json!(set);
        me["last"] = json!({});
        write_state(state, &st);
}

/// Sortie du jeu capturée (événements « log ») pour le filet de sécurité ; s'arrête quand on la libère
pub struct CrashWatch {
    app: AppHandle,
    id: Option<tauri::EventId>,
    lines: Arc<Mutex<Vec<String>>>,
}

impl Drop for CrashWatch {
    fn drop(&mut self) {
        if let Some(id) = self.id.take() {
            self.app.unlisten(id);
        }
    }
}

fn notice(app: &AppHandle, inst: &Instance, inactive: &[String], new: &[String], updated: &[String]) {
    let _ = app.emit("notice", json!({"mc": inst.mc_version, "inst": inst.name, "inactive": inactive, "new": new, "updated": updated}));
}

/// Avant le lancement : accorde les mods à la version de Minecraft, prévient l'interface (événement « notice »)
/// et commence à écouter la sortie du jeu
pub async fn before_launch(app: &AppHandle, cfg: &Config, inst: &Instance, gamedir: &Path, mods_dir: &Path, rep: &Reporter) -> CrashWatch {
    let mut updated: Vec<String> = vec![];
    if inst.loader != "vanilla" && cfg.opt_bool("auto_update_mods", true) {
        // chaque mod passe à sa dernière version compatible avant le jeu ; hors connexion ou trop long : on lance quand même
        rep.log("Mise à jour des mods...");
        let content_dir = mods_dir.parent().unwrap_or(gamedir).to_path_buf();
        let work = async {
            let mut u = crate::content::mr_update_all("mod", inst, &content_dir, rep).await.unwrap_or_default();
            if let Ok(n) = cf::update_all("mod", inst, &content_dir, &cf::key(cfg), rep).await { if n > 0 { u.push(format!("{n} mod(s) CurseForge")); } }
            u
        };
        if let Ok(u) = tokio::time::timeout(Duration::from_secs(75), work).await { updated = u; }
    }
    if inst.loader != "vanilla" {
        let r = sync_mods(inst, mods_dir, gamedir, &cf::key(cfg), &state_file(inst), false, rep).await;
        if !r.skipped && [&r.updated, &r.disabled, &r.enabled, &r.deps, &r.errors].iter().any(|v| !v.is_empty()) {
            rep.log(&report_text(&r));
        }
        if !r.inactive.is_empty() || !updated.is_empty() {
            notice(app, inst, &r.inactive, &r.disabled, &updated);
        }
    }
    if matches!(inst.loader.as_str(), "fabric" | "quilt") {
        // dernier mot : le dossier tel qu'il va être lancé ne doit contenir aucun conflit déclaré
        let fx = crate::compat::resolve(mods_dir, &inst.mc_version, &loaders_for(&inst.loader), rep).await;
        for x in &fx.replaced {
            rep.log(&format!("Compatibilité : {x}"));
        }
        if !fx.disabled.is_empty() {
            rep.log(&format!("Compatibilité : désactivé(s) : {}", fx.disabled.join(", ")));
            remember_disabled(&state_file(inst), inst, &fx.disabled);
            notice(app, inst, &fx.disabled, &fx.disabled, &[]);
        }
    }
    let lines: Arc<Mutex<Vec<String>>> = Arc::default();
    let buf = lines.clone();
    let id = (inst.loader != "vanilla").then(|| app.listen_any("log", move |e| {
        let line: String = serde_json::from_str(e.payload()).unwrap_or_default();
        let mut b = buf.lock().unwrap();
        b.push(line);
        if b.len() > 4000 {
            b.drain(..1000);
        }
    }));
    CrashWatch { app: app.clone(), id, lines }
}

/// Après un arrêt en erreur : si Fabric a refusé des mods, les désactive et demande une relance (une seule fois)
pub fn retry_after_crash(w: &mut CrashWatch, code: &Result<i32>, inst: &Instance, gamedir: &Path, mods_dir: &Path, rep: &Reporter) -> bool {
    let Some(id) = w.id.take() else { return false }; // pas de mods, ou relance déjà faite
    w.app.unlisten(id);
    if !matches!(code, Ok(c) if *c != 0 && *c != -1) {
        return false;
    }
    let mut text = w.lines.lock().unwrap().join("\n");
    // la sortie console peut être incomplète : on ajoute logs/latest.log s'il vient d'être écrit
    let log = gamedir.join("logs/latest.log");
    let recent = std::fs::metadata(&log).and_then(|m| m.modified()).ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|d| d < Duration::from_secs(300));
    if recent {
        text.push('\n');
        text.push_str(&std::fs::read_to_string(&log).unwrap_or_default());
    }
    let bad = disable_from_crash(mods_dir, &text, inst, &state_file(inst));
    if bad.is_empty() {
        return false;
    }
    rep.log(&format!("Mods incompatibles désactivés automatiquement, relance :\n   {}", bad.join("\n   ")));
    notice(&w.app, inst, &bad, &bad, &[]);
    true
}

async fn mr_get(path: &str) -> Result<Value> {
    let r = client().get(format!("{MR}{path}")).send().await?;
    if r.status().as_u16() == 404 {
        bail!("Projet Modrinth introuvable");
    }
    Ok(r.error_for_status()?.json().await?)
}

/// Fiche d'un projet : src = "mr" (id ou slug) ou "cf" (id numérique ou slug)
pub async fn fetch_detail(src: &str, ident: &str, kind: &str, inst: &Instance, key: &str) -> Result<Value> {
    let mc = inst.mc_version.as_str();
    let lds = loaders_for(&inst.loader);
    if src == "mr" {
        let p = mr_get(&format!("/project/{ident}")).await.map_err(|e| anyhow!("{e} : {ident}"))?;
        let id = p["id"].as_str().unwrap_or(ident).to_owned();
        let members_path = format!("/project/{id}/members");
        let versions_path = format!("/project/{id}/version");
        let (members, versions) = tokio::join!(mr_get(&members_path), mr_get(&versions_path));
        let author = members.ok().and_then(|ms| {
            let a = ms.as_array()?;
            a.iter().find(|m| m["role"] == "Owner").or(a.first()).and_then(|m| m.pointer("/user/username")?.as_str().map(str::to_owned))
        }).unwrap_or_default();
        let ptype = p["project_type"].as_str().unwrap_or("mod");
        let ok = p["game_versions"].as_array().is_some_and(|g| g.iter().any(|x| x == mc))
            && (lds.is_empty() || ptype != "mod" || p["loaders"].as_array().is_some_and(|l| l.iter().any(|x| lds.contains(&x.as_str().unwrap_or("")))));
        let mut links = Map::new();
        for (k, lbl) in [("source_url", "Code source"), ("issues_url", "Bugs"), ("wiki_url", "Wiki"), ("discord_url", "Discord")] {
            if let Some(u) = p[k].as_str().filter(|u| !u.is_empty()) {
                links.insert(lbl.into(), json!(u));
            }
        }
        let vers: Vec<Value> = versions.ok().and_then(|v| v.as_array().cloned()).unwrap_or_default().iter().take(10).map(|v| json!({
            "name": v["version_number"], "mc": v["game_versions"], "loaders": v["loaders"],
            "date": v["date_published"].as_str().unwrap_or("").chars().take(10).collect::<String>(), "type": v["version_type"],
        })).collect();
        return Ok(json!({
            "src": "mr", "id": id, "type": if kind.is_empty() { ptype } else { kind }, "title": p["title"], "author": author,
            "summary": p["description"], "body": p["body"], "body_fmt": "md", "icon_url": p["icon_url"].as_str().unwrap_or(""),
            "downloads": p["downloads"], "followers": p["followers"], "categories": p["categories"], "loaders": p["loaders"],
            "game_versions": p["game_versions"], "license": p.pointer("/license/name").and_then(Value::as_str).unwrap_or(""),
            "page": format!("https://modrinth.com/{ptype}/{}", p["slug"].as_str().unwrap_or(ident)), "links": links,
            "gallery": p["gallery"].as_array().into_iter().flatten().filter_map(|g| g["url"].as_str()).take(6).collect::<Vec<_>>(),
            "versions": vers, "compatible": ok, "updated": p["updated"].as_str().unwrap_or("").chars().take(10).collect::<String>(),
        }));
    }
    let id = match ident.parse::<u64>() {
        Ok(n) => n,
        Err(_) => cf::by_slug(ident, if kind.is_empty() { "mod" } else { kind }, key).await?["id"].as_u64().unwrap_or(0),
    };
    let mod_path = format!("/mods/{id}");
    let description_path = format!("/mods/{id}/description");
    let (m, body) = tokio::join!(cf::get(&mod_path, key, &[]), cf::get(&description_path, key, &[]));
    let m = m?["data"].clone();
    let body = body.ok().and_then(|b| b["data"].as_str().map(str::to_owned)).unwrap_or_default();
    let idx: Vec<&Value> = m["latestFilesIndexes"].as_array().into_iter().flatten().collect();
    let mut gv: Vec<String> = idx.iter().filter_map(|i| i["gameVersion"].as_str().map(str::to_owned)).collect::<HashSet<_>>().into_iter().collect();
    gv.sort_by(|a, b| b.cmp(a));
    let names = |l: u64| match l { 1 => Some("forge"), 4 => Some("fabric"), 5 => Some("quilt"), 6 => Some("neoforge"), _ => None };
    let mut lo: Vec<&str> = idx.iter().filter_map(|i| i["modLoader"].as_u64().and_then(names)).collect::<HashSet<_>>().into_iter().collect();
    lo.sort();
    let cid = cf::loader_id(&inst.loader).map(u64::from);
    let ok = idx.iter().any(|i| i["gameVersion"] == mc && (cid.is_none() || kind != "mod" || i["modLoader"].is_null() || i["modLoader"].as_u64() == cid));
    let mut links = Map::new();
    for (lbl, k) in [("Code source", "sourceUrl"), ("Bugs", "issuesUrl"), ("Wiki", "wikiUrl")] {
        if let Some(u) = m["links"][k].as_str().filter(|u| !u.is_empty()) {
            links.insert(lbl.into(), json!(u));
        }
    }
    Ok(json!({
        "src": "cf", "id": m["id"], "type": if kind.is_empty() { "mod" } else { kind }, "title": m["name"],
        "author": m.pointer("/authors/0/name").and_then(Value::as_str).unwrap_or(""), "summary": m["summary"], "body": body, "body_fmt": "html",
        "icon_url": m.pointer("/logo/thumbnailUrl").and_then(Value::as_str).unwrap_or(""), "downloads": m["downloadCount"].as_f64().unwrap_or(0.0) as u64,
        "followers": m["thumbsUpCount"], "categories": m["categories"].as_array().into_iter().flatten().map(|c| c["name"].clone()).collect::<Vec<_>>(),
        "loaders": lo, "game_versions": gv, "license": "", "page": m["links"]["websiteUrl"].as_str().unwrap_or(""), "links": links,
        "gallery": m["screenshots"].as_array().into_iter().flatten().filter_map(|s| s["thumbnailUrl"].as_str()).take(6).collect::<Vec<_>>(),
        "versions": [], "compatible": ok, "updated": m["dateModified"].as_str().unwrap_or("").chars().take(10).collect::<String>(),
    }))
}

fn info_cache() -> &'static Mutex<HashMap<String, Value>> {
    static C: OnceLock<Mutex<HashMap<String, Value>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

async fn mr_installed_info(paths: Vec<PathBuf>) -> Result<HashMap<PathBuf, Value>> {
    let hs: HashMap<String, PathBuf> = tokio::task::spawn_blocking(move || sha1_files(paths)).await?.into_iter().collect();
    let mut out = HashMap::new();
    if hs.is_empty() {
        return Ok(out);
    }
    let vs: Value = client().post(format!("{MR}/version_files")).json(&json!({"hashes": hs.keys().collect::<Vec<_>>(), "algorithm": "sha1"}))
        .send().await?.error_for_status()?.json().await?;
    let vs = vs.as_object().cloned().unwrap_or_default();
    let pids: Vec<&str> = vs.values().filter_map(|v| v["project_id"].as_str()).collect::<HashSet<_>>().into_iter().collect();
    if pids.is_empty() {
        return Ok(out);
    }
    let pr: Value = client().get(format!("{MR}/projects")).query(&[("ids", serde_json::to_string(&pids)?)]).send().await?.error_for_status()?.json().await?;
    let projs: HashMap<&str, &Value> = pr.as_array().into_iter().flatten().filter_map(|p| Some((p["id"].as_str()?, p))).collect();
    for (h, v) in &vs {
        if let (Some(p), Some(path)) = (v["project_id"].as_str().and_then(|id| projs.get(id)), hs.get(h)) {
            out.insert(path.clone(), json!({"title": p["title"], "icon": p["icon_url"].as_str().unwrap_or(""), "version": v["version_number"], "src": "mr", "id": p["id"]}));
        }
    }
    Ok(out)
}

/// Nom de fichier (sans .disabled) -> {title, icon, version, src, id}
pub async fn installed_info(gamedir: &Path, kind: &str, key: &str) -> HashMap<String, Value> {
    let paths: Vec<PathBuf> = std::fs::read_dir(gamedir.join(type_dir(kind))).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.is_file() && { let n = fname(p); let b = n.trim_end_matches(".disabled"); b.ends_with(".jar") || b.ends_with(".zip") })
        .collect();
    let sigs: HashMap<PathBuf, String> = paths.iter().map(|p| (p.clone(), cf::mod_sig(p))).collect();
    let mut known: HashMap<PathBuf, Value> = {
        let c = info_cache().lock().unwrap();
        sigs.iter().filter_map(|(p, s)| c.get(s).map(|v| (p.clone(), v.clone()))).collect()
    };
    let todo: Vec<PathBuf> = paths.iter().filter(|p| !known.contains_key(*p)).cloned().collect();
    if !todo.is_empty() {
        let mut info = mr_installed_info(todo.clone()).await.unwrap_or_default();
        let rest: Vec<PathBuf> = todo.into_iter().filter(|p| !info.contains_key(p)).collect();
        if !rest.is_empty() && !key.is_empty() {
            info.extend(cf::installed_info(rest, key).await.unwrap_or_default());
        }
        let mut c = info_cache().lock().unwrap();
        for (p, v) in info {
            if let Some(s) = sigs.get(&p) {
                c.insert(s.clone(), v.clone());
            }
            known.insert(p, v);
        }
    }
    known.into_iter().map(|(p, v)| (fname(&p).trim_end_matches(".disabled").to_owned(), v)).collect()
}

#[tauri::command]
pub async fn mods_check(app: AppHandle, state: State<'_, AppState>, name: String) -> Res<Value> {
    let (c, i) = state.inst(&name)?;
    let g = c.gamedir(&i);
    let mods_dir = content::prepare_instance_mods(&c, &i).map_err(err)?;
    let r = sync_mods(&i, &mods_dir, &g, &cf::key(&c), &state_file(&i), true, &Reporter::new(app)).await;
    Ok(json!({"text": report_text(&r), "report": r}))
}

#[tauri::command]
pub async fn mod_from_url(app: AppHandle, state: State<'_, AppState>, name: String, url: String, kind: String) -> Res<Vec<String>> {
    let (c, i) = state.inst(&name)?;
    let gd = if kind == "mod" {
        content::prepare_instance_mods(&c, &i).map_err(err)?;
        content::instance_content_dir(&c, &i)
    } else { c.gamedir(&i) };
    install_from_url(&url, &kind, &i, &gd, &cf::key(&c), &Reporter::new(app)).await.map_err(err)
}

#[tauri::command]
pub fn mod_parse_url(url: String) -> Option<Value> {
    parse_url(&url)
}

#[tauri::command]
pub async fn mod_detail(state: State<'_, AppState>, name: String, src: String, id: String, kind: String) -> Res<Value> {
    let (c, i) = state.inst(&name)?;
    fetch_detail(&src, &id, &kind, &i, &cf::key(&c)).await.map_err(err)
}

#[tauri::command]
pub async fn mods_info(state: State<'_, AppState>, name: String, kind: String) -> Res<HashMap<String, Value>> {
    let (c, i) = state.inst(&name)?;
    let gd = if kind == "mod" {
        content::prepare_instance_mods(&c, &i).map_err(err)?;
        content::instance_content_dir(&c, &i)
    } else { c.gamedir(&i) };
    Ok(installed_info(&gd, &kind, &cf::key(&c)).await)
}

#[tauri::command]
pub async fn cf_search(state: State<'_, AppState>, name: String, query: String, kind: String, offset: u32) -> Res<Value> {
    let (c, i) = state.inst(&name)?;
    cf::search(&query, &kind, &i, offset, &cf::key(&c)).await.map_err(err)
}

/// Catégorie « ⭐ Mods faits par l'équipe » : tous les mods du compte CurseForge de Bartaci (nouveaux inclus), filtrés par la recherche.
#[tauri::command]
pub async fn team_mods(state: State<'_, AppState>, name: String, query: String) -> Res<Value> {
    let (c, _i) = state.inst(&name)?;
    let mut hits = cf::team_hits(&cf::key(&c)).await.map_err(err)?;
    let q = query.trim().to_lowercase();
    if !q.is_empty() {
        hits.retain(|h| h["title"].as_str().unwrap_or("").to_lowercase().contains(&q)
            || h["description"].as_str().unwrap_or("").to_lowercase().contains(&q));
    }
    let total = hits.len();
    Ok(json!({"hits": hits, "total_hits": total}))
}

#[tauri::command]
pub async fn cf_install(app: AppHandle, state: State<'_, AppState>, name: String, pid: u64, kind: String) -> Res<Vec<String>> {
    let (c, i) = state.inst(&name)?;
    let gd = if kind == "mod" {
        content::prepare_instance_mods(&c, &i).map_err(err)?;
        content::instance_content_dir(&c, &i)
    } else { c.gamedir(&i) };
    cf::install(pid, &kind, &i, &gd, &cf::key(&c), &Reporter::new(app)).await.map_err(err)
}

#[tauri::command]
pub async fn cf_update_all(app: AppHandle, state: State<'_, AppState>, name: String, kind: String) -> Res<usize> {
    let (c, i) = state.inst(&name)?;
    let gd = if kind == "mod" {
        content::prepare_instance_mods(&c, &i).map_err(err)?;
        content::instance_content_dir(&c, &i)
    } else { c.gamedir(&i) };
    cf::update_all(&kind, &i, &gd, &cf::key(&c), &Reporter::new(app)).await.map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_output_parsing() {
        let log = "[12:00:01] [main/ERROR]: Incompatible mods found!\n\
            net.fabricmc.loader.impl.FormattedException: Mod resolution encountered an incompatible mod set!\n\
            A potential solution has been determined:\n\
            \t - Replace mod 'Sodium' (sodium) 0.5.8+mc1.20.4 with any version that is compatible with:\n\
            \t\t - minecraft 1.20.4\n\
            \t - Replace mod 'Fabric API' (fabric-api) 0.97.0 with version 0.98.0 or later.\n\
            More details:\n\
            \t - Mod 'Iris' (iris) 1.7.0+mc1.20.4 requires version 1.20.4 of 'Minecraft' (minecraft), but only the wrong version is present: 1.20.6!\n\
            \t - Mod 'Lithium' (lithium) 0.12.1 requires any version of mod 'Sodium' (sodium)\n\
            \t - Mod 'Mod Menu' (modmenu) is great\n";
        let ids = crash_ids(log);
        let mut v: Vec<&str> = ids.iter().map(String::as_str).collect();
        v.sort();
        assert_eq!(v, ["iris", "lithium", "sodium"]);
        // sans le message d'erreur de Fabric : rien
        assert!(crash_ids("Mod 'Iris' (iris) 1.7.0 requires version 1.20.4").is_empty());
        assert!(crash_ids("Mod resolution failed\nReplace mod 'X' (minecraft) 1").is_empty());
    }

    #[test]
    fn fabric_constraints() {
        let t = |c: Value, mc: &str| fabric_ok(&c, mc);
        assert_eq!(t(json!("*"), "1.21.1"), Some(true));
        assert_eq!(t(json!(">=1.20 <1.21"), "1.20.4"), Some(true));
        assert_eq!(t(json!(">=1.20 <1.21"), "1.21"), Some(false));
        assert_eq!(t(json!("1.20.x"), "1.20.6"), Some(true));
        assert_eq!(t(json!("1.20.x"), "1.21"), Some(false));
        assert_eq!(t(json!("~1.20.4"), "1.20.6"), Some(true));
        assert_eq!(t(json!("~1.20.4"), "1.21"), Some(false));
        assert_eq!(t(json!("^1.19"), "1.21.1"), Some(true));
        assert_eq!(t(json!("1.20.1"), "1.20.1"), Some(true));
        assert_eq!(t(json!("1.20.1"), "1.20.2"), Some(false));
        assert_eq!(t(json!(["1.19.4", "1.20.1"]), "1.20.1"), Some(true));
        assert_eq!(t(json!([">1.21"]), "1.21"), Some(false));
        assert_eq!(t(json!(">=1.21-rc.1"), "1.21.1"), Some(true));
        assert_eq!(t(json!("abc"), "1.21"), None);
    }

    #[test]
    fn urls() {
        let p = parse_url("https://modrinth.com/mod/sodium/versions").unwrap();
        assert_eq!((p["kind"].as_str(), p["type"].as_str(), p["slug"].as_str()), (Some("mr"), Some("mod"), Some("sodium")));
        let p = parse_url("modrinth.com/shader/complementary-reimagined").unwrap();
        assert_eq!((p["type"].as_str(), p["slug"].as_str()), (Some("shader"), Some("complementary-reimagined")));
        let p = parse_url("https://www.curseforge.com/minecraft/mc-mods/jei/files").unwrap();
        assert_eq!((p["kind"].as_str(), p["type"].as_str(), p["slug"].as_str()), (Some("cf"), Some("mod"), Some("jei")));
        let p = parse_url("https://www.curseforge.com/minecraft/texture-packs/faithful-32x").unwrap();
        assert_eq!(p["type"].as_str(), Some("resourcepack"));
        let p = parse_url("https://cdn.modrinth.com/data/AANobbMI/versions/x/sodium-fabric-0.6.0.jar").unwrap();
        assert_eq!(p["kind"].as_str(), Some("jar"));
        assert!(parse_url("https://example.com/page").is_none());
        assert_eq!(percent_decode("Mon%20Mod%2B1.jar"), "Mon Mod+1.jar");
    }
}

async fn alt_search(mc: &str, lds: &[&str], q: &str, cats: &[String]) -> Vec<Value> {
    let mut facets = vec![json!(["project_type:mod"]), json!([format!("versions:{mc}")])];
    if !lds.is_empty() { facets.push(json!(lds.iter().map(|l| format!("categories:{l}")).collect::<Vec<_>>())); }
    if !cats.is_empty() { facets.push(json!(cats.iter().map(|c| format!("categories:{c}")).collect::<Vec<_>>())); }
    let idx = if q.is_empty() { "downloads" } else { "relevance" };
    let Ok(r) = client().get(format!("{MR}/search")).query(&[("query", q), ("facets", &Value::Array(facets).to_string()), ("limit", "12"), ("index", idx)]).send().await else { return vec![] };
    if !r.status().is_success() { return vec![]; }
    r.json::<Value>().await.ok().and_then(|v| v["hits"].as_array().cloned()).unwrap_or_default()
}

/// Pour chaque mod (nom de fichier) sans version compatible : cherche des mods de la même catégorie qui en ont une.
#[tauri::command]
pub async fn mods_alternatives(state: State<'_, AppState>, name: String, names: Vec<String>) -> Res<Value> {
    const GENERIC: [&str; 16] = ["fabric", "forge", "neoforge", "quilt", "legacy-fabric", "liteloader", "rift", "modloader", "bukkit", "spigot", "paper", "purpur", "sponge", "folia", "datapack", "library"];
    let (c, i) = state.inst(&name)?;
    let dir = content::instance_mods_dir(&c, &i);
    let lds = loaders_for(&i.loader);
    let (tail, loaderwords, ext) = (regex::Regex::new(r"[-_+ ]?\d[\w.+-]*$").unwrap(), regex::Regex::new(r"(?i)\b(fabric|forge|neoforge|quilt|mc)\b|\b\d[\w.+-]*\b").unwrap(), regex::Regex::new(r"\.jar(\.disabled)?$").unwrap());
    let mut out = Map::new();
    for n in names {
        let file = [dir.join(format!("{n}.disabled")), dir.join(&n)].into_iter().find(|p| p.exists());
        let base = ext.replace(&n, "").to_string();
        let mut title = tail.replace(&base, "").replace(['-', '_'], " ").trim().to_string();
        let (mut cats, mut pid): (Vec<String>, String) = (vec![], String::new());
        if let Some(f) = file {
            if let Some((hash, _)) = sha1_files(vec![f]).into_iter().next() {
                if let Ok(r) = client().post(format!("{MR}/version_files")).json(&json!({"hashes": [hash], "algorithm": "sha1"})).send().await {
                    if let Some(ver) = r.json::<Value>().await.ok().and_then(|v| v.as_object().and_then(|m| m.values().next().cloned())) {
                        pid = ver["project_id"].as_str().unwrap_or("").to_string();
                        if let Ok(pr) = mr_get(&format!("/project/{pid}")).await {
                            if let Some(t) = pr["title"].as_str() { title = t.to_string(); }
                            cats = pr["categories"].as_array().into_iter().flatten().filter_map(|c| c.as_str()).filter(|c| !GENERIC.contains(c)).map(str::to_string).collect();
                        }
                    }
                }
            }
        }
        let clean = { let s = loaderwords.replace_all(&title, " ").split_whitespace().collect::<Vec<_>>().join(" "); if s.is_empty() { title.clone() } else { s } };
        let words: Vec<&str> = clean.split_whitespace().filter(|w| w.chars().count() > 2).collect();
        let mut passes: Vec<(String, Vec<String>)> = vec![(clean.clone(), cats.iter().take(2).cloned().collect()), (clean.clone(), vec![])];
        if words.len() > 1 { passes.push((words[0].to_string(), cats.iter().take(1).cloned().collect())); }
        if !cats.is_empty() { passes.push((String::new(), cats.iter().take(2).cloned().collect())); }   // sans catégorie connue : pas de recherche « tout le monde »
        let mut seen: HashSet<String> = HashSet::from([pid.clone()]);
        let mut alts: Vec<Value> = vec![];
        'p: for (q, cl) in passes {
            for h in alt_search(&i.mc_version, &lds, &q, &cl).await {
                let id = h["project_id"].as_str().unwrap_or("").to_string();
                if id.is_empty() || !seen.insert(id.clone()) { continue; }
                alts.push(json!({"src": "mr", "project_id": id, "slug": h["slug"], "title": h["title"], "description": h["description"], "downloads": h["downloads"], "icon_url": h["icon_url"]}));
                if alts.len() >= 5 { break 'p; }
            }
        }
        out.insert(n, json!({"title": title, "alts": alts}));
    }
    Ok(Value::Object(out))
}