//! Installation de Minecraft : version.json (+ héritage des loaders), bibliothèques, assets, Java de Mojang.
//! Remplace minecraft-launcher-lib. Même arborescence que le launcher officiel (.minecraft partagé).
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::net::{self, download_all, Dl, Reporter};

pub const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const LIBRARIES: &str = "https://libraries.minecraft.net/";
const RESOURCES: &str = "https://resources.download.minecraft.net/";
const JAVA_ALL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

pub fn os_name() -> &'static str {
    if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "osx" } else { "linux" }
}

fn arch_bits() -> &'static str {
    if cfg!(target_pointer_width = "64") { "64" } else { "32" }
}

/// Évalue une liste de règles Mojang. `feature` répond aux fonctionnalités (quick play, démo...).
pub fn rules_ok(rules: Option<&Value>, feature: &dyn Fn(&str) -> bool) -> bool {
    let Some(rules) = rules.and_then(Value::as_array) else { return true };
    let mut allowed = false;
    for r in rules {
        let mut matches = true;
        if let Some(os) = r.get("os") {
            if let Some(n) = os.get("name").and_then(Value::as_str) {
                matches &= n == os_name();
            }
            if let Some(a) = os.get("arch").and_then(Value::as_str) {
                matches &= match a {
                    "x86" => cfg!(target_arch = "x86"),
                    "arm64" => cfg!(target_arch = "aarch64"),
                    _ => true,
                };
            }
        }
        if let Some(f) = r.get("features").and_then(Value::as_object) {
            for (k, v) in f {
                matches &= feature(k) == v.as_bool().unwrap_or(false);
            }
        }
        if matches {
            allowed = r.get("action").and_then(Value::as_str) == Some("allow");
        }
    }
    allowed
}

fn no_features(_: &str) -> bool { false }

pub fn version_dir(mc: &Path, id: &str) -> PathBuf { mc.join("versions").join(id) }
pub fn version_json(mc: &Path, id: &str) -> PathBuf { version_dir(mc, id).join(format!("{id}.json")) }

pub fn read_version(mc: &Path, id: &str) -> Result<Value> {
    let p = version_json(mc, id);
    let s = std::fs::read_to_string(&p).with_context(|| format!("version {id} introuvable ({})", p.display()))?;
    Ok(serde_json::from_str(s.trim_start_matches('\u{feff}'))?)
}

fn concat(a: Option<&Value>, b: Option<&Value>) -> Value {
    let mut out: Vec<Value> = a.and_then(Value::as_array).cloned().unwrap_or_default();
    out.extend(b.and_then(Value::as_array).cloned().unwrap_or_default());
    Value::Array(out)
}

/// version.json complet (fusionné avec inheritsFrom). `_jar` = id de la version dont on utilise le .jar.
pub fn resolve(mc: &Path, id: &str) -> Result<Value> {
    let child = read_version(mc, id)?;
    let own_jar = version_dir(mc, id).join(format!("{id}.jar")).exists() || child.get("downloads").and_then(|d| d.get("client")).is_some();
    let Some(parent_id) = child.get("inheritsFrom").and_then(Value::as_str).map(str::to_owned) else {
        let mut v = child;
        v["_jar"] = json!(id);
        return Ok(v);
    };
    let parent = resolve(mc, &parent_id)?;
    let mut out = parent.clone();
    let o = out.as_object_mut().ok_or_else(|| anyhow!("version {parent_id} invalide"))?;
    for (k, v) in child.as_object().cloned().unwrap_or_default() {
        match k.as_str() {
            "inheritsFrom" => {}
            // bibliothèques du loader en premier (elles gagnent en cas de doublon)
            "libraries" => { o.insert(k, concat(Some(&v), parent.get("libraries"))); }
            "arguments" => {
                let pa = parent.get("arguments");
                let mut m = Map::new();
                m.insert("game".into(), concat(pa.and_then(|a| a.get("game")), v.get("game")));
                m.insert("jvm".into(), concat(pa.and_then(|a| a.get("jvm")), v.get("jvm")));
                o.insert(k, Value::Object(m));
            }
            _ => { o.insert(k, v); }
        }
    }
    let jar = child.get("jar").and_then(Value::as_str).map(str::to_owned)
        .unwrap_or_else(|| if own_jar { id.to_owned() } else { parent["_jar"].as_str().unwrap_or(&parent_id).to_owned() });
    o.insert("_jar".into(), json!(jar));
    o.insert("id".into(), json!(id));
    Ok(out)
}

/// "group:artifact:version[:classifier][@ext]" -> chemin maven
pub fn maven_path(name: &str, classifier: Option<&str>) -> Option<String> {
    let (coord, ext) = name.split_once('@').unwrap_or((name, "jar"));
    let p: Vec<&str> = coord.split(':').collect();
    if p.len() < 3 {
        return None;
    }
    let cls = classifier.or(p.get(3).copied());
    let file = match cls {
        Some(c) => format!("{}-{}-{}.{}", p[1], p[2], c, ext),
        None => format!("{}-{}.{}", p[1], p[2], ext),
    };
    Some(format!("{}/{}/{}/{}", p[0].replace('.', "/"), p[1], p[2], file))
}

/// Clé de doublon : group:artifact[:classifier] (la version est ignorée)
fn lib_key(name: &str) -> String {
    let p: Vec<&str> = name.split('@').next().unwrap_or(name).split(':').collect();
    match p.len() {
        0..=2 => name.to_owned(),
        3 => format!("{}:{}", p[0], p[1]),
        _ => format!("{}:{}:{}", p[0], p[1], p[3]),
    }
}

pub struct Libs {
    pub classpath: Vec<PathBuf>,
    /// jars de natives à extraire (ancien format) + liste d'exclusions
    pub natives: Vec<(PathBuf, Vec<String>)>,
    pub downloads: Vec<Dl>,
}

fn artifact_dl(lib_dir: &Path, base_url: &str, a: Option<&Value>, name: &str, classifier: Option<&str>, lib: &Value) -> Option<(PathBuf, Option<Dl>)> {
    let path = a.and_then(|a| a.get("path")).and_then(Value::as_str).map(str::to_owned).or_else(|| maven_path(name, classifier))?;
    let file = lib_dir.join(&path);
    let url = match a.and_then(|a| a.get("url")).and_then(Value::as_str) {
        Some("") => None, // fichier généré localement (installeurs Forge) : rien à télécharger
        Some(u) => Some(u.to_owned()),
        None => Some(format!("{}/{}", base_url.trim_end_matches('/'), path)),
    };
    let sha1 = a.and_then(|a| a.get("sha1")).or_else(|| if classifier.is_none() { lib.get("sha1") } else { None })
        .and_then(Value::as_str).map(str::to_owned);
    let size = a.and_then(|a| a.get("size")).or_else(|| if classifier.is_none() { lib.get("size") } else { None }).and_then(Value::as_u64);
    let dl = url.map(|u| Dl::new(u, file.clone(), sha1, size));
    Some((file, dl))
}

pub fn libraries(mc: &Path, v: &Value) -> Libs {
    let lib_dir = mc.join("libraries");
    let mut out = Libs { classpath: vec![], natives: vec![], downloads: vec![] };
    let mut seen = HashSet::new();
    for lib in v.get("libraries").and_then(Value::as_array).into_iter().flatten() {
        if !rules_ok(lib.get("rules"), &no_features) {
            continue;
        }
        let Some(name) = lib.get("name").and_then(Value::as_str) else { continue };
        let base = lib.get("url").and_then(Value::as_str).unwrap_or(LIBRARIES);
        let downloads = lib.get("downloads");
        let native_cls = lib.get("natives").and_then(|n| n.get(os_name())).and_then(Value::as_str)
            .map(|c| c.replace("${arch}", arch_bits()));

        // artefact principal (absent pour les vieilles bibliothèques qui ne sont que des natives)
        let artifact = downloads.and_then(|d| d.get("artifact"));
        if artifact.is_some() || native_cls.is_none() {
            if let Some((file, dl)) = artifact_dl(&lib_dir, base, artifact, name, None, lib) {
                // natives au nouveau format (1.19+, "...:natives-windows") : LWJGL les extrait lui-même depuis le classpath
                if seen.insert(lib_key(name)) {
                    out.classpath.push(file);
                    out.downloads.extend(dl);
                }
            }
        }
        if let Some(cls) = native_cls {
            let a = downloads.and_then(|d| d.get("classifiers")).and_then(|c| c.get(&cls));
            if let Some((file, dl)) = artifact_dl(&lib_dir, base, a, name, Some(&cls), lib) {
                out.downloads.extend(dl);
                let excl = lib.get("extract").and_then(|e| e.get("exclude")).and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                    .unwrap_or_else(|| vec!["META-INF/".into()]);
                out.natives.push((file, excl));
            }
        }
    }
    out
}

pub struct AssetIndex {
    pub id: String,
    pub virtual_: bool,
    pub map_to_resources: bool,
    pub objects: Vec<(String, String, u64)>, // (nom, hash, taille)
}

pub fn read_asset_index(mc: &Path, v: &Value) -> Option<AssetIndex> {
    let id = v.get("assetIndex").and_then(|a| a.get("id")).and_then(Value::as_str)
        .or_else(|| v.get("assets").and_then(Value::as_str))?.to_owned();
    let idx: Value = serde_json::from_slice(&std::fs::read(mc.join("assets/indexes").join(format!("{id}.json"))).ok()?).ok()?;
    let objects = idx.get("objects").and_then(Value::as_object).map(|o| {
        o.iter().filter_map(|(k, x)| Some((k.clone(), x.get("hash")?.as_str()?.to_owned(), x.get("size").and_then(Value::as_u64).unwrap_or(0)))).collect()
    }).unwrap_or_default();
    Some(AssetIndex {
        id,
        virtual_: idx.get("virtual").and_then(Value::as_bool).unwrap_or(false),
        map_to_resources: idx.get("map_to_resources").and_then(Value::as_bool).unwrap_or(false),
        objects,
    })
}

pub fn object_path(mc: &Path, hash: &str) -> PathBuf {
    mc.join("assets/objects").join(&hash[..2]).join(hash)
}

/// Marqueur "assets déjà vérifiés" pour un index donné : évite de re-vérifier (stat) des dizaines de
/// milliers de fichiers à chaque lancement quand rien n'a changé depuis la dernière installation.
fn assets_marker(mc: &Path, assets_id: &str) -> PathBuf {
    mc.join("assets/indexes").join(format!("{assets_id}.verified"))
}

/// Supprime le marqueur pour forcer une re-vérification complète des assets au prochain lancement
/// (bouton « Réparer / Vérifier les fichiers »).
pub fn forget_assets_verified(mc: &Path, v: &Value) {
    if let Some(idx) = v.get("assetIndex").and_then(|a| a.get("id")).and_then(Value::as_str)
        .or_else(|| v.get("assets").and_then(Value::as_str)) {
        let _ = std::fs::remove_file(assets_marker(mc, idx));
    }
}

/// Copie les assets pour les très vieilles versions (index « virtual » ou « map_to_resources »)
pub fn copy_legacy_assets(mc: &Path, idx: &AssetIndex, gamedir: &Path) -> Option<PathBuf> {
    let target = if idx.map_to_resources {
        gamedir.join("resources")
    } else if idx.virtual_ {
        mc.join("assets/virtual").join(&idx.id)
    } else {
        return None;
    };
    for (name, hash, _) in &idx.objects {
        let dst = target.join(name);
        if !dst.exists() {
            if let Some(p) = dst.parent() { let _ = std::fs::create_dir_all(p); }
            let _ = std::fs::copy(object_path(mc, hash), &dst);
        }
    }
    Some(target)
}

async fn fetch_manifest_entry(id: &str) -> Result<Value> {
    let man: Value = net::get_json(MANIFEST).await?;
    man["versions"].as_array().and_then(|vs| vs.iter().find(|v| v["id"] == id).cloned())
        .ok_or_else(|| anyhow!("Version {id} inconnue chez Mojang"))
}

/// Télécharge le version.json officiel s'il manque
pub async fn ensure_vanilla_json(mc: &Path, id: &str, rep: &Reporter) -> Result<()> {
    let p = version_json(mc, id);
    if p.exists() {
        return Ok(());
    }
    rep.status(&format!("Téléchargement de Minecraft {id}..."));
    let e = fetch_manifest_entry(id).await?;
    let url = e["url"].as_str().ok_or_else(|| anyhow!("manifeste invalide"))?;
    download_all(vec![Dl::new(url, p, e["sha1"].as_str().map(str::to_owned), None)], rep, "Version").await?;
    Ok(())
}

/// Tout ce qu'il faut pour lancer une version déjà décrite par son version.json (jar, bibliothèques, assets, logs)
pub async fn install_files(mc: &Path, id: &str, rep: &Reporter) -> Result<Value> {
    // parents d'abord (ex : fabric -> vanilla)
    let mut chain = vec![id.to_owned()];
    loop {
        let cur = read_version(mc, chain.last().unwrap())?;
        match cur.get("inheritsFrom").and_then(Value::as_str) {
            Some(p) if !chain.iter().any(|c| c == p) => {
                ensure_vanilla_json(mc, p, rep).await?;
                chain.push(p.to_owned());
            }
            _ => break,
        }
    }
    let v = resolve(mc, id)?;
    let mut jobs = Vec::new();

    // .jar du jeu
    let jar_id = v["_jar"].as_str().unwrap_or(id).to_owned();
    if let Some(c) = v.get("downloads").and_then(|d| d.get("client")) {
        if let Some(u) = c["url"].as_str() {
            jobs.push(Dl::new(u, version_dir(mc, &jar_id).join(format!("{jar_id}.jar")), c["sha1"].as_str().map(str::to_owned), c["size"].as_u64()));
        }
    }
    jobs.extend(libraries(mc, &v).downloads);

    // config de logs (corrige aussi Log4Shell sur les vieilles versions)
    if let Some(f) = v.pointer("/logging/client/file") {
        if let (Some(u), Some(fid)) = (f["url"].as_str(), f["id"].as_str()) {
            jobs.push(Dl::new(u, mc.join("assets/log_configs").join(fid), f["sha1"].as_str().map(str::to_owned), f["size"].as_u64()));
        }
    }

    // index des assets (nécessaire pour connaître la liste des objets)
    if let Some(ai) = v.get("assetIndex") {
        if let (Some(aid), Some(u)) = (ai["id"].as_str(), ai["url"].as_str()) {
            let p = mc.join("assets/indexes").join(format!("{aid}.json"));
            download_all(vec![Dl::new(u, p, ai["sha1"].as_str().map(str::to_owned), ai["size"].as_u64())], rep, "Index des ressources").await?;
        }
    }
    let assets_id = v.get("assetIndex").and_then(|a| a.get("id")).and_then(Value::as_str)
        .or_else(|| v.get("assets").and_then(Value::as_str)).map(str::to_owned);
    let marker = assets_id.as_deref().map(|aid| assets_marker(mc, aid));
    let already_verified = marker.as_ref().is_some_and(|m| m.exists());
    if !already_verified {
        if let Some(idx) = read_asset_index(mc, &v) {
            for (_, h, size) in &idx.objects {
                jobs.push(Dl::new(format!("{RESOURCES}{}/{}", &h[..2], h), object_path(mc, h), Some(h.clone()), Some(*size)));
            }
        }
    }
    let n = download_all(jobs, rep, &format!("Installation de {id}")).await?;
    if n > 0 {
        rep.log(&format!("{n} fichier(s) téléchargé(s) pour {id}"));
    }
    if !already_verified {
        if let Some(m) = marker {
            let _ = std::fs::write(m, "ok");
        }
    }
    Ok(v)
}

fn loader_meta(loader: &str) -> Option<&'static str> {
    match loader {
        "fabric" | "solvarix" => Some("https://meta.fabricmc.net/v2"),
        "quilt" => Some("https://meta.quiltmc.org/v3"),
        "legacyfabric" => Some("https://meta.legacyfabric.net/v2"),
        _ => None,
    }
}

/// Versions de Minecraft prises en charge par un loader (None = pas de filtre / hors ligne)
pub async fn supported_versions(loader: &str) -> Option<Vec<String>> {
    if matches!(loader, "forge" | "neoforge" | "optifine") { return crate::forge::supported_versions(loader).await; }
    let base = loader_meta(loader)?;
    let v: Value = net::get_json(&format!("{base}/versions/game")).await.ok()?;
    Some(v.as_array()?.iter().filter_map(|g| g["version"].as_str().map(str::to_owned)).collect())
}

const CORE_VERSION: &str = "0.1.1";
const FABRIC_LOADER_VERSION: &str = "0.20.1";

/// Loader Solvarix : profil de version (même schéma que Fabric) qui lance SolvarixBootstrap.
/// Le jar core est un asset privé de la release core-v{CORE_VERSION} : son adresse API est écrite dans le profil.
async fn install_solvarix(mc: &Path, mcv: &str) -> Result<String> {
    let jar = format!("core-{CORE_VERSION}.jar");
    let mut rq = net::client()
        .get(format!("https://api.github.com/repos/lilyandu56/SolvarixLauncher/releases/tags/core-v{CORE_VERSION}"))
        .header("Accept", "application/vnd.github+json");
    if let Some(t) = net::github_token() { rq = rq.bearer_auth(t); }
    let rel: Value = rq.send().await?.error_for_status()?.json().await?;
    let api_url = rel["assets"].as_array().into_iter().flatten()
        .find(|a| a["name"].as_str() == Some(jar.as_str()))
        .and_then(|a| a["url"].as_str())
        .ok_or_else(|| anyhow!("asset {jar} introuvable dans la release core-v{CORE_VERSION}"))?
        .to_owned();
    let id = format!("solvarix-{mcv}");
    let profile = json!({
        "id": id,
        "inheritsFrom": mcv,
        "type": "release",
        "mainClass": "net.solvarix.core.SolvarixBootstrap",
        "libraries": [
            { "name": format!("net.solvarix:core:{CORE_VERSION}"),
              "downloads": { "artifact": { "path": format!("net/solvarix/core/{CORE_VERSION}/{jar}"), "url": api_url } } },
            { "name": format!("net.fabricmc:fabric-loader:{FABRIC_LOADER_VERSION}"), "url": "https://maven.fabricmc.net/" }
        ]
    });
    let p = version_json(mc, &id);
    std::fs::create_dir_all(p.parent().unwrap())?;
    std::fs::write(&p, serde_json::to_vec_pretty(&profile)?)?;
    Ok(id)
}

async fn install_loader(mc: &Path, loader: &str, mcv: &str, rep: &Reporter) -> Result<String> {
    if loader == "solvarix" { return install_solvarix(mc, mcv).await; }
    let base = loader_meta(loader).ok_or_else(|| anyhow!("loader {loader} non géré"))?;
    rep.status(&format!("Recherche de {loader} pour {mcv}..."));
    let list: Value = net::get_json(&format!("{base}/versions/loader/{mcv}")).await?;
    let list = list.as_array().filter(|l| !l.is_empty()).ok_or_else(|| anyhow!("Aucun {loader} disponible pour {mcv}"))?;
    let pick = list.iter()
        .find(|e| e["loader"]["stable"].as_bool().unwrap_or(!e["loader"]["version"].as_str().unwrap_or("").contains("beta")))
        .unwrap_or(&list[0]);
    let lv = pick["loader"]["version"].as_str().ok_or_else(|| anyhow!("réponse {loader} invalide"))?;
    let profile: Value = net::get_json(&format!("{base}/versions/loader/{mcv}/{lv}/profile/json")).await?;
    let id = profile["id"].as_str().ok_or_else(|| anyhow!("profil {loader} invalide"))?.to_owned();
    let p = version_json(mc, &id);
    std::fs::create_dir_all(p.parent().unwrap())?;
    std::fs::write(&p, serde_json::to_vec_pretty(&profile)?)?;
    Ok(id)
}

/// Installe (si besoin) la version de l'instance et retourne l'id à lancer
pub async fn ensure_installed(mc: &Path, loader: &str, mcv: &str, installed_id: &str, rep: &Reporter) -> Result<(String, Value)> {
    let id = if !installed_id.is_empty() && version_json(mc, installed_id).exists() && !crate::forge::broken(mc, loader, installed_id) {
        installed_id.to_owned()
    } else {
        match loader {
            "vanilla" => {
                ensure_vanilla_json(mc, mcv, rep).await?;
                mcv.to_owned()
            }
            "fabric" | "quilt" | "legacyfabric" | "solvarix" => {
                ensure_vanilla_json(mc, mcv, rep).await?;
                install_loader(mc, loader, mcv, rep).await?
            }
            "forge" | "neoforge" | "optifine" => crate::forge::install(mc, loader, mcv, rep).await?,
            other => bail!(
                "L'installation de {other} n'est pas encore disponible dans la version Rust.\n\
                 Installe cette version une fois avec le launcher officiel, puis « Ajouter une version de .minecraft »."
            ),
        }
    };
    let v = install_files(mc, &id, rep).await?;
    Ok((id, v))
}

fn java_platform() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "windows-x64",
        ("windows", "aarch64") => "windows-arm64",
        ("windows", _) => "windows-x86",
        ("macos", "aarch64") => "mac-os-arm64",
        ("macos", _) => "mac-os",
        (_, "x86") => "linux-i386",
        _ => "linux",
    }
}

fn java_exe(dir: &Path) -> PathBuf {
    if cfg!(windows) {
        dir.join("bin/java.exe")
    } else if cfg!(target_os = "macos") {
        dir.join("jre.bundle/Contents/Home/bin/java")
    } else {
        dir.join("bin/java")
    }
}

/// Java demandé par la version (javaVersion.component), téléchargé chez Mojang au besoin
pub async fn ensure_java(mc: &Path, v: &Value, rep: &Reporter) -> Result<PathBuf> {
    let comp = v.pointer("/javaVersion/component").and_then(Value::as_str).unwrap_or("jre-legacy").to_owned();
    let plat = java_platform();
    let dir = mc.join("runtime").join(&comp).join(plat).join(&comp);
    let exe = java_exe(&dir);
    if exe.exists() {
        return Ok(exe);
    }
    rep.status(&format!("Téléchargement de Java ({comp})..."));
    let all: Value = net::get_json(JAVA_ALL).await?;
    let url = all.pointer(&format!("/{plat}/{comp}/0/manifest/url")).and_then(Value::as_str)
        .ok_or_else(|| anyhow!("Java {comp} indisponible pour {plat}"))?.to_owned();
    let man: Value = net::get_json(&url).await?;
    let mut jobs = Vec::new();
    let mut exec = Vec::new();
    let mut links = Vec::new();
    for (path, f) in man["files"].as_object().into_iter().flatten() {
        let target = dir.join(path);
        match f["type"].as_str() {
            Some("directory") => { std::fs::create_dir_all(&target)?; }
            Some("file") => {
                let raw = &f["downloads"]["raw"];
                if let Some(u) = raw["url"].as_str() {
                    jobs.push(Dl::new(u, target.clone(), raw["sha1"].as_str().map(str::to_owned), raw["size"].as_u64()));
                    if f["executable"].as_bool().unwrap_or(false) { exec.push(target); }
                }
            }
            Some("link") => { if let Some(t) = f["target"].as_str() { links.push((target, t.to_owned())); } }
            _ => {}
        }
    }
    download_all(jobs, rep, &format!("Java {comp}")).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for p in exec {
            let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755));
        }
        for (p, t) in links {
            let _ = std::os::unix::fs::symlink(t, p);
        }
    }
    #[cfg(not(unix))]
    let _ = (exec, links);
    if exe.exists() { Ok(exe) } else { bail!("Java {comp} installé mais introuvable ({})", exe.display()) }
}
