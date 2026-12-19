//! Forge et NeoForge : choix de la version (promotions / maven-metadata), puis installation côté client en lisant
//! nous-mêmes l'installeur officiel (install_profile.json + version.json + processors), comme minecraft-launcher-lib.
//! Pas besoin de launcher_profiles.json ni d'interface Swing ; les téléchargements passent par net::download_all.
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::install::{self, maven_path};
use crate::net::{self, download_all, Reporter};

const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";
const FORGE_FILES: &str = "https://files.minecraftforge.net/net/minecraftforge/forge";
const NEO_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged";
const BMCL: &str = "https://bmclapi2.bangbang93.com/optifine";

/// "21.1.265-beta" -> [21, 1, 265] (les morceaux non numériques valent 0, comme _key dans solvarix_neoforge.py)
pub fn version_key(v: &str) -> Vec<u64> {
    v.split("-beta").next().unwrap_or(v).split(['.', '-']).map(|x| x.parse().unwrap_or(0)).collect()
}

fn unstable(v: &str) -> bool {
    let l = v.to_lowercase();
    l.contains("beta") || l.contains("alpha")
}

/// Version complète de Forge ("1.21.1-52.1.21") : recommandée, sinon la dernière, sinon la plus récente du maven.
/// `versions` = liste du maven-metadata.json pour toutes les versions (ancienne -> récente).
pub fn choose_forge(promos: &Value, versions: &[String], mc: &str) -> Option<String> {
    let mut mine: Vec<&String> = versions.iter().filter(|v| v.split('-').next() == Some(mc)).collect();
    mine.sort_by_key(|v| version_key(v.split_once('-').map(|x| x.1).unwrap_or(v)));
    for tag in ["recommended", "latest"] {
        let Some(p) = promos.get(format!("{mc}-{tag}")).and_then(Value::as_str) else { continue };
        let want = format!("{mc}-{p}");
        // les vieilles versions portent un suffixe de branche : 1.7.10-10.13.4.1614-1.7.10
        if let Some(v) = mine.iter().find(|v| ***v == want || v.starts_with(&format!("{want}-"))) {
            return Some((*v).clone());
        }
        if mine.is_empty() {
            return Some(want);
        }
    }
    mine.last().map(|v| (*v).clone())
}

async fn find_forge(mc: &str) -> Result<String> {
    let promotions_url = format!("{FORGE_FILES}/promotions_slim.json");
    let metadata_url = format!("{FORGE_FILES}/maven-metadata.json");
    let (promos, meta) = tokio::join!(
        net::get_json::<Value>(&promotions_url),
        net::get_json::<Value>(&metadata_url),
    );
    let promos = promos.map(|p| p["promos"].clone()).unwrap_or(Value::Null);
    let list: Vec<String> = meta.ok().and_then(|m| m.get(mc).and_then(Value::as_array).cloned()).unwrap_or_default()
        .iter().filter_map(Value::as_str).map(str::to_owned).collect();
    choose_forge(&promos, &list, mc).ok_or_else(|| anyhow!("Aucun Forge disponible pour {mc}"))
}

/// Préfixe des versions NeoForge d'une version de Minecraft : 1.21.1 -> "21.1.", 1.21 -> "21.0.", 26.1 -> "26.1.0.", 26.1.2 -> "26.1.2."
pub fn neo_prefix(mc: &str) -> String {
    let p: Vec<&str> = mc.split('.').collect();
    if p.first() == Some(&"1") && p.len() >= 2 {
        return format!("{}.{}.", p[1], p.get(2).unwrap_or(&"0"));
    }
    if p.len() == 2 { format!("{mc}.0.") } else { format!("{mc}.") }
}

/// Version de Minecraft d'une version NeoForge (inverse de neo_prefix) ; None pour les versions spéciales
pub fn neo_mc(v: &str) -> Option<String> {
    let p: Vec<&str> = v.split('-').next()?.split('.').collect();
    let major: u32 = p.first()?.parse().ok()?;
    let minor = *p.get(1)?;
    minor.parse::<u32>().ok()?;
    if major >= 26 {
        let patch = p.get(2).copied().unwrap_or("0");
        return Some(if patch == "0" { format!("{major}.{minor}") } else { format!("{major}.{minor}.{patch}") });
    }
    if major < 20 {
        return None; // 0.25w14craftmine & co
    }
    Some(if minor == "0" { format!("1.{major}") } else { format!("1.{major}.{minor}") })
}

/// Dernière version stable (sinon la dernière bêta) parmi les versions NeoForge de cette version de Minecraft
pub fn choose_neoforge(versions: &[String], mc: &str) -> Option<String> {
    let pre = if mc == "1.20.1" { "1.20.1-".to_owned() } else { neo_prefix(mc) };
    let mut vs: Vec<&String> = versions.iter().filter(|v| v.starts_with(&pre)).collect();
    vs.sort_by_key(|v| version_key(v));
    vs.iter().rev().find(|v| !unstable(v)).or(vs.last()).map(|v| (*v).clone())
}

fn xml_versions(xml: &str) -> Vec<String> {
    xml.split("<version>").skip(1).filter_map(|s| s.split("</version>").next()).map(|s| s.trim().to_owned()).collect()
}

/// (artefact, version) : NeoForge 1.20.1 est publié sous net.neoforged:forge
async fn find_neoforge(mc: &str) -> Result<(&'static str, String)> {
    let art = if mc == "1.20.1" { "forge" } else { "neoforge" };
    let r = net::client().get(format!("{NEO_MAVEN}/{art}/maven-metadata.xml")).send().await?.error_for_status()?;
    let vs = xml_versions(&r.text().await?);
    let v = choose_neoforge(&vs, mc).ok_or_else(|| anyhow!("Aucun NeoForge disponible pour {mc}"))?;
    Ok((art, v))
}

fn sup_cache() -> &'static Mutex<HashMap<String, Vec<String>>> {
    static C: OnceLock<Mutex<HashMap<String, Vec<String>>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// L'installeur existe à partir de Forge 1.5.2
fn forge_mc_ok(mc: &str) -> bool {
    let p: Vec<u32> = mc.split('.').map(|x| x.parse().unwrap_or(u32::MAX)).collect();
    if p.iter().any(|x| *x == u32::MAX) || p.len() < 2 {
        return false;
    }
    p[0] > 1 || (p[1], p.get(2).copied().unwrap_or(0)) >= (5, 2)
}

/// Équivalent de solvarix_loaders.supported_mc pour Forge, NeoForge et OptiFine (None = inconnu / hors ligne)
pub async fn supported_versions(loader: &str) -> Option<Vec<String>> {
    if let Some(v) = sup_cache().lock().unwrap().get(loader) {
        return Some(v.clone());
    }
    let list: Vec<String> = match loader {
        "forge" => {
            let m: Value = net::get_json(&format!("{FORGE_FILES}/maven-metadata.json")).await.ok()?;
            m.as_object()?.keys().filter(|k| forge_mc_ok(k)).cloned().collect()
        }
        "neoforge" => {
            let r = net::client().get(format!("{NEO_MAVEN}/neoforge/maven-metadata.xml")).send().await.ok()?.error_for_status().ok()?;
            let mut v: Vec<String> = xml_versions(&r.text().await.ok()?).iter().filter_map(|v| neo_mc(v)).collect();
            v.push("1.20.1".into());
            v.sort();
            v.dedup();
            v
        }
        "optifine" => {
            // uniquement les versions qui ont au moins une version STABLE (pas seulement des pré-versions)
            let l: Value = net::get_json(&format!("{BMCL}/versionList")).await.ok()?;
            let mut v: Vec<String> = l.as_array()?.iter()
                .filter(|x| crate::optifine::stable(x))
                .filter_map(|x| x["mcversion"].as_str().map(str::to_owned)).collect();
            v.sort();
            v.dedup();
            v
        }
        _ => return None,
    };
    if list.is_empty() {
        return None;
    }
    sup_cache().lock().unwrap().insert(loader.to_owned(), list.clone());
    Some(list)
}

pub(crate) fn lib_file(mc: &Path, coord: &str) -> Option<PathBuf> {
    maven_path(coord, None).map(|p| mc.join("libraries").join(p))
}

/// Remplace {CLE} par sa valeur puis résout [groupe:artefact:version] en chemin de bibliothèque
pub fn resolve_arg(arg: &str, vars: &HashMap<String, String>, mc: &Path) -> String {
    if let Some(v) = vars.get(arg) {
        return v.clone();
    }
    let mut s = arg.to_owned();
    if s.contains('{') {
        for (k, v) in vars {
            if s.contains(k.as_str()) {
                s = s.replace(k.as_str(), v);
            }
        }
    }
    if s.len() > 2 && s.starts_with('[') && s.ends_with(']') {
        if let Some(p) = lib_file(mc, &s[1..s.len() - 1]) {
            return p.display().to_string();
        }
    }
    s
}

fn read_entry(z: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Result<Vec<u8>> {
    let mut e = z.by_name(name.trim_start_matches('/')).with_context(|| format!("{name} absent de l'installeur"))?;
    let mut buf = Vec::new();
    e.read_to_end(&mut buf)?;
    Ok(buf)
}

/// Copie maven/** de l'installeur dans libraries (jar universel, shim...)
fn extract_maven(z: &mut zip::ZipArchive<std::fs::File>, mc: &Path) -> Result<usize> {
    let mut n = 0;
    for i in 0..z.len() {
        let mut e = z.by_index(i)?;
        let Some(rel) = e.name().strip_prefix("maven/").map(str::to_owned) else { continue };
        if e.is_dir() || rel.is_empty() || rel.contains("..") {
            continue;
        }
        let dst = mc.join("libraries").join(&rel);
        if std::fs::metadata(&dst).is_ok_and(|m| m.len() == e.size()) {
            continue;
        }
        if let Some(p) = dst.parent() {
            std::fs::create_dir_all(p)?;
        }
        let mut buf = Vec::new();
        e.read_to_end(&mut buf)?;
        std::fs::write(&dst, buf)?;
        n += 1;
    }
    Ok(n)
}

fn main_class(jar: &Path) -> Result<String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(jar).with_context(|| format!("{} introuvable", jar.display()))?)?;
    let mf = String::from_utf8_lossy(&read_entry(&mut z, "META-INF/MANIFEST.MF")?).replace("\r\n", "\n").replace("\n ", "");
    mf.lines().find_map(|l| l.strip_prefix("Main-Class:")).map(|s| s.trim().to_owned())
        .ok_or_else(|| anyhow!("Main-Class absent de {}", jar.display()))
}

#[cfg(windows)]
fn no_window(c: &mut tokio::process::Command) {
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}
#[cfg(not(windows))]
fn no_window(_: &mut tokio::process::Command) {}

/// Lance `java args...` et renvoie la sortie ; erreur avec la fin de la sortie si le code est non nul
pub(crate) async fn java_run(java: &Path, args: &[String], cwd: &Path) -> Result<String> {
    let mut c = tokio::process::Command::new(java);
    c.args(args).current_dir(cwd).stdin(std::process::Stdio::null());
    no_window(&mut c);
    let o = c.output().await.map_err(|e| anyhow!("Impossible de démarrer Java ({}) : {e}", java.display()))?;
    let out = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    if !o.status.success() {
        let tail: String = out.chars().rev().take(600).collect::<Vec<_>>().into_iter().rev().collect();
        bail!("code {} :\n{tail}", o.status.code().unwrap_or(-1));
    }
    Ok(out)
}

/// Exécute les processors « client » (dé-obfuscation, binpatch...) de l'installeur
async fn run_processors(profile: &Value, vars: &HashMap<String, String>, mc: &Path, java: &Path, tmp: &Path, rep: &Reporter) -> Result<()> {
    let procs: Vec<&Value> = profile["processors"].as_array().into_iter().flatten()
        .filter(|p| p["sides"].as_array().is_none_or(|s| s.iter().any(|x| x == "client")))
        .collect();
    let total = procs.len();
    for (i, p) in procs.iter().enumerate() {
        let jar = p["jar"].as_str().ok_or_else(|| anyhow!("processor sans jar"))?;
        let outputs: Vec<(String, String)> = p["outputs"].as_object().into_iter().flatten()
            .map(|(k, v)| (resolve_arg(k, vars, mc), resolve_arg(v.as_str().unwrap_or(""), vars, mc)))
            .collect();
        // déjà fait lors d'une installation précédente : on saute
        if !outputs.is_empty() && outputs.iter().all(|(f, h)| net::sha1_file(Path::new(f)).is_some_and(|x| x.eq_ignore_ascii_case(h))) {
            continue;
        }
        let name = jar.split(':').nth(1).unwrap_or(jar);
        rep.progress(&format!("Installation du loader : {name}"), i, total);
        let jar_path = lib_file(mc, jar).ok_or_else(|| anyhow!("artefact invalide : {jar}"))?;
        let mut cp = vec![jar_path.display().to_string()];
        for c in p["classpath"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            cp.extend(lib_file(mc, c).map(|x| x.display().to_string()));
        }
        let sep = if cfg!(windows) { ";" } else { ":" };
        let mut args = vec!["-cp".to_owned(), cp.join(sep), main_class(&jar_path)?];
        args.extend(p["args"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|a| resolve_arg(a, vars, mc)));
        java_run(java, &args, tmp).await.map_err(|e| anyhow!("Étape « {name} » de l'installeur en échec ({e})"))?;
        for (f, h) in &outputs {
            match net::sha1_file(Path::new(f)) {
                Some(x) if x.eq_ignore_ascii_case(h) => {}
                got => {
                    let _ = std::fs::remove_file(f);
                    bail!("Fichier généré invalide ({f}) : {}", if got.is_some() { "somme de contrôle différente" } else { "absent" });
                }
            }
        }
    }
    rep.progress("Installation du loader", total, total);
    Ok(())
}

/// Installe Forge / NeoForge depuis l'URL de leur installeur. Minecraft vanilla doit être prêt (jar + Java).
async fn run_installer(mc: &Path, mcv: &str, url: &str, label: &str, rep: &Reporter) -> Result<String> {
    // Minecraft vanilla complet : le jar sert d'entrée aux processors, son Java les exécute
    install::ensure_vanilla_json(mc, mcv, rep).await?;
    let vanilla = install::install_files(mc, mcv, rep).await?;
    let java = install::ensure_java(mc, &vanilla, rep).await?;

    rep.status(&format!("Téléchargement de {label}..."));
    let tmp = std::env::temp_dir().join(format!("solvarix-loader-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&tmp)?;
    let res = async {
        let installer = tmp.join("installer.jar");
        std::fs::write(&installer, net::get_bytes(url).await.with_context(|| format!("installeur de {label} introuvable"))?)?;
        let mut z = zip::ZipArchive::new(std::fs::File::open(&installer)?).context("installeur invalide")?;
        let profile: Value = serde_json::from_slice(&read_entry(&mut z, "install_profile.json")?)?;
        extract_maven(&mut z, mc)?;

        // ancien format (Forge 1.5.2 à 1.12.2 de l'époque) : versionInfo + jar universel
        if let Some(vi) = profile.get("versionInfo") {
            let id = vi["id"].as_str().ok_or_else(|| anyhow!("versionInfo sans id"))?.to_owned();
            let p = install::version_json(mc, &id);
            std::fs::create_dir_all(p.parent().unwrap())?;
            std::fs::write(&p, serde_json::to_vec_pretty(vi)?)?;
            let ins = &profile["install"];
            if let (Some(path), Some(file)) = (ins["path"].as_str(), ins["filePath"].as_str()) {
                if let Some(dst) = lib_file(mc, path) {
                    std::fs::create_dir_all(dst.parent().unwrap())?;
                    std::fs::write(dst, read_entry(&mut z, file)?)?;
                }
            }
            return Ok(id);
        }

        // format moderne : version.json + bibliothèques + processors
        let vraw = read_entry(&mut z, profile["json"].as_str().unwrap_or("/version.json"))?;
        let vj: Value = serde_json::from_slice(&vraw)?;
        let id = vj["id"].as_str().ok_or_else(|| anyhow!("version.json sans id"))?.to_owned();
        let mut jobs = install::libraries(mc, &json!({ "libraries": profile["libraries"] })).downloads;
        jobs.extend(install::libraries(mc, &vj).downloads);
        download_all(jobs, rep, &format!("Bibliothèques de {label}")).await?;

        let mut vars: HashMap<String, String> = HashMap::new();
        let jar = install::version_dir(mc, mcv).join(format!("{mcv}.jar"));
        vars.insert("{SIDE}".into(), "client".into());
        vars.insert("{MINECRAFT_JAR}".into(), jar.display().to_string());
        vars.insert("{MINECRAFT_VERSION}".into(), mcv.into());
        vars.insert("{ROOT}".into(), mc.display().to_string());
        vars.insert("{INSTALLER}".into(), installer.display().to_string());
        vars.insert("{LIBRARY_DIR}".into(), mc.join("libraries").display().to_string());
        for (k, v) in profile["data"].as_object().into_iter().flatten() {
            let val = v["client"].as_str().unwrap_or("");
            let out = if val.len() >= 2 && val.starts_with('\'') && val.ends_with('\'') {
                val[1..val.len() - 1].to_owned() // littéral (souvent une somme de contrôle)
            } else if let Some(inner) = val.strip_prefix('/') {
                // fichier contenu dans l'installeur (ex : data/client.lzma)
                let dst = tmp.join(inner.replace('/', "_"));
                std::fs::write(&dst, read_entry(&mut z, val)?)?;
                dst.display().to_string()
            } else {
                resolve_arg(val, &HashMap::new(), mc)
            };
            vars.insert(format!("{{{k}}}"), out);
        }
        run_processors(&profile, &vars, mc, &java, &tmp, rep).await?;

        let p = install::version_json(mc, &id);
        std::fs::create_dir_all(p.parent().unwrap())?;
        std::fs::write(&p, &vraw)?;
        Ok(id)
    }.await;
    let _ = std::fs::remove_dir_all(&tmp);
    res
}

/// Point d'entrée appelé par install::ensure_installed pour forge / neoforge / optifine. Retourne l'id installé.
pub async fn install(mc: &Path, loader: &str, mcv: &str, rep: &Reporter) -> Result<String> {
    let id = match loader {
        "forge" => {
            rep.status(&format!("Recherche de Forge pour {mcv}..."));
            let v = find_forge(mcv).await?;
            rep.log(&format!("Installation de Forge {v}"));
            run_installer(mc, mcv, &format!("{FORGE_MAVEN}/{v}/forge-{v}-installer.jar"), &format!("Forge {v}"), rep).await?
        }
        "neoforge" => {
            rep.status(&format!("Recherche de NeoForge pour {mcv}..."));
            let (art, v) = find_neoforge(mcv).await?;
            rep.log(&format!("Installation de NeoForge {v}"));
            run_installer(mc, mcv, &format!("{NEO_MAVEN}/{art}/{v}/{art}-{v}-installer.jar"), &format!("NeoForge {v}"), rep).await?
        }
        "optifine" => crate::optifine::install(mc, mcv, rep).await?,
        other => bail!("Loader inconnu : {other}"),
    };
    if broken(mc, loader, &id) {
        bail!("Installation de {loader} incomplète (bibliothèque ou jar manquant) pour {mcv}");
    }
    Ok(id)
}

fn file_ok(p: &Path) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() > 0)
}

/// true si une installation Forge / NeoForge / OptiFine existante est incomplète : fichiers générés localement
/// (introuvables en ligne) manquants. Équivalent de solvarix_loaders.broken() ; les autres fichiers sont
/// re-téléchargés par install_files.
pub fn broken(mc: &Path, loader: &str, id: &str) -> bool {
    if !matches!(loader, "forge" | "neoforge" | "optifine") {
        return false;
    }
    let Ok(v) = install::read_version(mc, id) else { return true };
    for lib in v["libraries"].as_array().into_iter().flatten() {
        let Some(name) = lib["name"].as_str() else { continue };
        let generated = lib.pointer("/downloads/artifact/url").and_then(Value::as_str) == Some("");
        if (generated || name.starts_with("optifine:")) && lib_file(mc, name).is_some_and(|p| !file_ok(&p)) {
            return true;
        }
    }
    // NeoForge 20.2+ : le jar patché n'est pas listé dans version.json
    let game: Vec<&str> = v.pointer("/arguments/game").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
    if let Some(i) = game.iter().position(|a| *a == "--fml.neoForgeVersion") {
        if let Some(nv) = game.get(i + 1) {
            if lib_file(mc, &format!("net.neoforged:neoforge:{nv}:client")).is_some_and(|p| !file_ok(&p)) {
                return true;
            }
        }
    }
    false
}
