//! Boost FPS, recommandations personnalisées (questionnaire) : partie sans IA de solvarix_boost.py.
//! Le profil du questionnaire reste dans config.json sous `solvarix_profile` (styles, look, prio, freq, multi).
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, State};

use crate::config::{self, Instance};
use crate::net::{client, Reporter};
use crate::tools::{count_mods, ctx, has_shaders, recommend_ram, JVM_FLAGS};
use crate::{err, AppState, Res};

const API: &str = "https://api.modrinth.com/v2";

/// (nom, description, réglages de options.txt)
pub const LEVELS: &[(&str, &str, &[(&str, &str)])] = &[
    ("Équilibré", "Bon compromis entre fluidité et beauté.", &[
        ("renderDistance", "12"), ("simulationDistance", "10"), ("maxFps", "144"), ("particles", "1"), ("entityShadows", "true"),
        ("biomeBlendRadius", "3"), ("mipmapLevels", "4"), ("entityDistanceScaling", "1.0"), ("enableVsync", "false")]),
    ("Performance", "Moins de lag : distance réduite, moins de particules et d'ombres.", &[
        ("renderDistance", "8"), ("simulationDistance", "6"), ("maxFps", "260"), ("particles", "2"), ("entityShadows", "false"),
        ("biomeBlendRadius", "1"), ("mipmapLevels", "2"), ("entityDistanceScaling", "0.75"), ("enableVsync", "false")]),
    ("Ultra boost", "FPS maximum pour les petits PC (le jeu sera moins joli).", &[
        ("renderDistance", "6"), ("simulationDistance", "5"), ("maxFps", "260"), ("particles", "2"), ("entityShadows", "false"),
        ("biomeBlendRadius", "0"), ("mipmapLevels", "0"), ("entityDistanceScaling", "0.5"), ("enableVsync", "false")]),
];

pub const PERF_MODS: &[(&str, &str)] = &[("sodium", "Sodium"), ("lithium", "Lithium"), ("ferrite-core", "FerriteCore"),
    ("entityculling", "Entity Culling"), ("immediatelyfast", "ImmediatelyFast"), ("modernfix", "ModernFix")];

const FOLDERS: &[&str] = &["mods", "shaderpacks", "resourcepacks"];

fn is_fabric(i: &Instance) -> bool {
    matches!(i.loader.as_str(), "fabric" | "quilt" | "solvarix")
}

/// Noms de fichiers normalisés + projets Modrinth reconnus par empreinte SHA-1 (quel que soit le nom du fichier)
#[derive(Default)]
pub struct Have {
    pub names: HashSet<String>,
    pub ids: HashSet<String>,
    pub slugs: HashSet<String>,
}

fn norm(n: &str) -> String {
    n.to_lowercase().replace(['-', '_', ' '], "")
}

/// Vrai si ce projet est déjà téléchargé : « sodium » correspond à « sodium-fabric-0.5.jar » mais pas à « sodium-extra »
pub fn has_proj(h: &Have, slug: &str, pid: Option<&str>) -> bool {
    static REST: OnceLock<Regex> = OnceLock::new();
    let rest = REST.get_or_init(|| Regex::new(r"^(?:(?:r|v|mc|fabric|forge|neoforge|quilt|mod|shaders?|shaderpack)*[\d.+]|\.(?:jar|zip)$)").unwrap());
    if h.slugs.contains(slug) || pid.is_some_and(|p| h.ids.contains(p)) {
        return true;
    }
    let k = slug.to_lowercase().replace(['-', '_'], "");
    h.names.iter().any(|n| n.starts_with(&k) && (n.len() == k.len() || rest.is_match(&n[k.len()..])))
}

fn local_names(gd: &Path) -> (HashSet<String>, Vec<PathBuf>) {
    let mut names = HashSet::new();
    let mut files = Vec::new();
    for k in FOLDERS {
        for e in std::fs::read_dir(gd.join(k)).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let low = n.to_lowercase();
            if e.path().is_file() && (low.ends_with(".jar") || low.ends_with(".zip")) {
                files.push(e.path());
            }
            names.insert(norm(&n));
        }
    }
    (names, files)
}

/// SHA-1 des fichiers (mis en cache selon chemin / taille / date)
fn hashes(files: &[PathBuf]) -> Vec<String> {
    static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    files.iter().filter_map(|p| {
        let m = std::fs::metadata(p).ok()?;
        let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
        let key = format!("{}|{}|{t}", p.display(), m.len());
        if let Some(h) = cache.lock().unwrap().get(&key) {
            return Some(h.clone());
        }
        let h = crate::net::sha1_file(p)?;
        cache.lock().unwrap().insert(key, h.clone());
        Some(h)
    }).collect()
}

pub async fn installed(gd: &Path) -> Have {
    let gd2 = gd.to_path_buf();
    let Ok((names, hs)) = tokio::task::spawn_blocking(move || { let (n, f) = local_names(&gd2); (n, hashes(&f)) }).await else { return Have::default() };
    let mut h = Have { names, ..Default::default() };
    if hs.is_empty() {
        return h;
    }
    let found: Option<Value> = async {
        client().post(format!("{API}/version_files")).json(&json!({"hashes": hs, "algorithm": "sha1"})).send().await.ok()?
            .error_for_status().ok()?.json().await.ok()
    }.await;
    h.ids = found.as_ref().and_then(Value::as_object).into_iter().flatten()
        .filter_map(|(_, v)| v["project_id"].as_str().map(str::to_owned)).collect();
    if !h.ids.is_empty() {
        let ids: Vec<&String> = h.ids.iter().collect();
        let url = format!("{API}/projects?ids={}", urlenc(&serde_json::to_string(&ids).unwrap_or_default()));
        if let Ok(ps) = crate::net::get_json::<Value>(&url).await {
            h.slugs = ps.as_array().into_iter().flatten().filter_map(|p| p["slug"].as_str().map(str::to_owned)).collect();
        }
    }
    h
}

fn urlenc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[tauri::command]
pub fn boost_levels() -> Value {
    json!({
        "levels": LEVELS.iter().map(|(n, d, o)| json!({"name": n, "desc": d, "opts": o.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>()})).collect::<Vec<_>>(),
        "mods": PERF_MODS.iter().map(|(_, n)| n).collect::<Vec<_>>(),
    })
}

/// Booster : réglages vidéo (avec sauvegarde de options.txt), mods de performance, RAM + G1GC.
/// Retourne la liste des actions faites (segments à traduire).
#[tauri::command]
pub async fn boost_apply(app: AppHandle, state: State<'_, AppState>, name: String, level: usize, video: bool, mods: bool, ram: bool) -> Res<Vec<String>> {
    let (cfg, inst, gd) = ctx(&state, &name)?;
    crate::content::prepare_instance_mods(&cfg, &inst).map_err(err)?;
    let mods_home = crate::content::instance_content_dir(&cfg, &inst);
    let lvl = LEVELS.get(level).ok_or("niveau inconnu")?.2;
    let mut res = Vec::new();
    if video {
        let p = gd.join("options.txt");
        let pairs: Vec<(String, String)> = lvl.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
            if p.exists() {
                std::fs::copy(&p, p.with_file_name("options.txt.solvarix_backup"))?;
            }
            crate::tools::write_opts(&p, &pairs)
        }).await.map_err(err)?.map_err(err)?;
        res.push("Réglages vidéo appliqués".to_owned());
    }
    if mods && is_fabric(&inst) {
        let rep = Reporter::new(app);
        let have = installed(&mods_home).await;
        let mut n = 0;
        for (slug, _) in PERF_MODS {
            if has_proj(&have, slug, None) {
                continue;
            }
            match crate::content::mr_install(slug, "mod", &inst, &mods_home, &rep).await {
                Ok(f) => n += f.len(),
                Err(e) => rep.log(&format!("{slug} : {e}")),
            }
        }
        res.push(format!("{n} fichier(s) de mods ajouté(s)"));
    }
    if ram {
        let g = mods_home.clone();
        let rec = tokio::task::spawn_blocking(move || recommend_ram(count_mods(&g), has_shaders(&g), config::total_ram_mb())).await.map_err(err)?;
        state.edit(|c| if let Some(i) = c.find_mut(&name) {
            i.ram = rec;
            if i.jvm.trim().is_empty() {
                i.jvm = JVM_FLAGS.into();
            }
        })?;
        res.push(format!("RAM : {rec} Mo"));
    }
    Ok(res)
}

/// Remet options.txt tel qu'avant le dernier boost
#[tauri::command]
pub fn boost_restore(state: State<AppState>, name: String) -> Res<bool> {
    let gd = ctx(&state, &name)?.2;
    let b = gd.join("options.txt.solvarix_backup");
    if !b.is_file() {
        return Ok(false);
    }
    std::fs::copy(b, gd.join("options.txt")).map_err(err)?;
    Ok(true)
}

#[tauri::command]
pub fn reco_profile_get(state: State<AppState>) -> Value {
    state.cfg().extra.get("solvarix_profile").cloned().unwrap_or_else(|| json!({}))
}

#[tauri::command]
pub fn reco_profile_set(state: State<AppState>, styles: Vec<String>, look: String, prio: String, freq: Option<String>, multi: Option<String>) -> Res<()> {
    let allowed_styles = ["survival", "pvp", "creative", "tech", "explore"];
    let (freq, multi) = (freq.unwrap_or_else(|| "reg".into()), multi.unwrap_or_else(|| "solo".into()));
    if !["rare", "reg", "intense"].contains(&freq.as_str()) || !["solo", "friends", "servers"].contains(&multi.as_str()) {
        return Err("Préférences de recommandations invalides.".into());
    }
    if styles.len() > 5 || styles.iter().any(|s| !allowed_styles.contains(&s.as_str())) {
        return Err("Styles de jeu invalides.".into());
    }
    if !["any", "real", "vanilla", "cartoon"].contains(&look.as_str())
        || !["", "bal", "fps", "beauty"].contains(&prio.as_str())
    {
        return Err("Préférences de recommandations invalides.".into());
    }
    state.edit(|c| {
        c.extra.insert("solvarix_profile".into(), json!({"styles": styles, "look": look, "prio": prio, "freq": freq, "multi": multi}));
    })
}

/// Mode d'alimentation Windows « Hautes performances »
#[tauri::command]
pub async fn power_high() -> Res<bool> {
    if !cfg!(windows) {
        return Ok(false);
    }
    let out = tokio::process::Command::new("powercfg").args(["/setactive", "8c5e7fda-e8bf-4a96-9a85-a6e9e61e5f2c"]).output().await.map_err(err)?;
    Ok(out.status.success())
}

/// 0 = PC modeste, 1 = correct, 2 = puissant ; la priorité (fps / beauté) décale d'un cran
pub fn tier_of(ram_mb: u64, cores: usize, prio: &str) -> usize {
    let gb = ram_mb as f64 / 1024.0;
    let t: i64 = if gb >= 15.0 && cores >= 8 { 2 } else if gb >= 7.0 { 1 } else { 0 };
    let adj = match prio { "fps" => -1, "beauty" => 1, _ => 0 };
    (t + adj).clamp(0, 2) as usize
}

fn shaders_for(tier: usize) -> &'static [&'static str] {
    match tier {
        0 => &["miniature-shader", "complementary-reimagined"],
        1 => &["complementary-reimagined", "bsl-shaders", "miniature-shader"],
        _ => &["complementary-unbound", "photon-shader", "bsl-shaders", "euphoria-patches"],
    }
}

fn mods_for(style: &str) -> &'static [&'static str] {
    match style {
        "survival" => &["appleskin", "jade", "xaeros-minimap", "mouse-tweaks", "farmers-delight"],
        "creative" => &["worldedit", "litematica", "mouse-tweaks"],
        "pvp" => &["entityculling", "immediatelyfast", "sodium-extra", "modmenu"],
        "tech" => &["create", "emi", "litematica", "jade"],
        "explore" => &["terralith", "xaeros-minimap", "waystones", "jade"],
        _ => &[],
    }
}

/// Shaders (3 max) et mods (8 max) à proposer, sans ceux déjà installés
pub fn reco_lists(styles: &[String], look: &str, tier: usize, fab: bool, has: &dyn Fn(&str) -> bool) -> (Vec<String>, Vec<String>) {
    let pref: &[&str] = match look { "cartoon" => &["miniature-shader"], "real" => &["photon-shader", "bsl-shaders", "complementary-unbound"], _ => &[] };
    let mut sh: Vec<&str> = shaders_for(tier).to_vec();
    sh.sort_by_key(|s| !pref.contains(s));
    let sh: Vec<String> = sh.into_iter().filter(|s| !has(s)).take(3).map(str::to_owned).collect();
    let mut mods: Vec<&str> = if fab { vec!["sodium", "lithium"] } else { vec![] };
    let survival = ["survival".to_owned()];
    for s in if styles.is_empty() { &survival[..] } else { styles } {
        mods.extend(mods_for(s));
    }
    if !sh.is_empty() && fab {
        mods.push("iris");
    }
    let mut seen: Vec<String> = Vec::new();
    for m in mods {
        if !seen.iter().any(|x| x == m) && !has(m) {
            seen.push(m.to_owned());
        }
    }
    seen.truncate(8);
    (sh, seen)
}

fn card(x: &Value) -> Value {
    json!({"slug": x["slug"], "id": x["id"].as_str().or(x["project_id"].as_str()), "title": x["title"], "description": x["description"],
           "downloads": x["downloads"], "icon_url": x["icon_url"]})
}

#[tauri::command]
pub async fn reco_build(state: State<'_, AppState>, name: String) -> Res<Value> {
    let (c, inst, _) = ctx(&state, &name)?;
    crate::content::prepare_instance_mods(&c, &inst).map_err(err)?;
    let mods_home = crate::content::instance_content_dir(&c, &inst);
    let p = c.extra.get("solvarix_profile").cloned().unwrap_or(json!({}));
    let styles: Vec<String> = p["styles"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    let look = p["look"].as_str().unwrap_or("any").to_owned();
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let tier = tier_of(config::total_ram_mb(), cores, p["prio"].as_str().unwrap_or(""));
    let have = installed(&mods_home).await;
    let fab = is_fabric(&inst);
    let (sh, mods) = reco_lists(&styles, &look, tier, fab, &|s| has_proj(&have, s, None));
    let ids: Vec<&String> = sh.iter().chain(&mods).collect();
    let mut info: HashMap<String, Value> = HashMap::new();
    if !ids.is_empty() {
        let url = format!("{API}/projects?ids={}", urlenc(&serde_json::to_string(&ids).unwrap_or_default()));
        if let Ok(v) = crate::net::get_json::<Value>(&url).await {
            for x in v.as_array().into_iter().flatten() {
                if let Some(s) = x["slug"].as_str() {
                    info.insert(s.to_owned(), x.clone());
                }
            }
        }
    }
    let pick = |l: &[String]| -> Vec<Value> {
        l.iter().filter_map(|x| info.get(x)).filter(|x| !has_proj(&have, x["slug"].as_str().unwrap_or(""), x["id"].as_str())).map(card).collect()
    };
    let q = match look.as_str() { "real" => "realistic", "vanilla" => "faithful", "cartoon" => "cartoon", _ => "default" };
    let mut packs = Vec::new();
    for facets in [format!(r#"[["project_type:resourcepack"],["versions:{}"]]"#, inst.mc_version), r#"[["project_type:resourcepack"]]"#.to_owned()] {
        let r = client().get(format!("{API}/search")).query(&[("query", q), ("facets", &facets), ("index", "downloads"), ("limit", "4")]).send().await;
        let hits: Vec<Value> = match r {
            Ok(r) => r.json::<Value>().await.ok().and_then(|v| v["hits"].as_array().cloned()).unwrap_or_default(),
            Err(_) => vec![],
        };
        if !hits.is_empty() {
            packs = hits.iter().filter(|h| !has_proj(&have, h["slug"].as_str().unwrap_or(""), h["project_id"].as_str())).map(card).collect();
            break;
        }
    }
    if info.is_empty() && packs.is_empty() && !ids.is_empty() {
        return Err("Impossible de charger les recommandations (connexion ?)".into());
    }
    Ok(json!({"tier": tier, "fabric": fab, "shaders": pick(&sh), "mods": pick(&mods), "packs": packs}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn have(names: &[&str]) -> Have {
        Have { names: names.iter().map(|n| norm(n)).collect(), ..Default::default() }
    }

    #[test]
    fn installed_detection() {
        let h = have(&["sodium-fabric-0.5.11+mc1.21.jar", "Sodium-Extra-0.6.jar", "ComplementaryReimagined_r5.2.zip", "lithium.jar"]);
        assert!(has_proj(&h, "sodium", None));
        assert!(has_proj(&h, "sodium-extra", None));
        assert!(has_proj(&h, "lithium", None));
        assert!(has_proj(&h, "complementary-reimagined", None));
        assert!(!has_proj(&have(&["sodium-extra-0.6.jar"]), "sodium", None));
        assert!(!has_proj(&h, "iris", None));
        let mut h2 = Have::default();
        h2.slugs.insert("iris".into());
        h2.ids.insert("YL57xq9U".into());
        assert!(has_proj(&h2, "iris", None) && has_proj(&h2, "x", Some("YL57xq9U")));
    }

    #[test]
    fn tiers() {
        assert_eq!(tier_of(16384, 8, ""), 2);
        assert_eq!(tier_of(16384, 4, ""), 1);
        assert_eq!(tier_of(16384, 8, "fps"), 1);
        assert_eq!(tier_of(4096, 4, "beauty"), 1);
        assert_eq!(tier_of(4096, 4, "fps"), 0);
        assert_eq!(tier_of(32768, 16, "beauty"), 2);
    }

    #[test]
    fn recommendations() {
        let none = |_: &str| false;
        let (sh, mods) = reco_lists(&[], "real", 2, true, &none);
        assert_eq!(sh, vec!["complementary-unbound", "photon-shader", "bsl-shaders"]);
        assert_eq!(mods, vec!["sodium", "lithium", "appleskin", "jade", "xaeros-minimap", "mouse-tweaks", "farmers-delight", "iris"]);
        let (sh, mods) = reco_lists(&["pvp".into(), "creative".into()], "cartoon", 0, false, &|s| s == "miniature-shader");
        assert_eq!(sh, vec!["complementary-reimagined"]);
        assert_eq!(mods, vec!["entityculling", "immediatelyfast", "sodium-extra", "modmenu", "worldedit", "litematica", "mouse-tweaks"]);
        let (_, mods) = reco_lists(&["tech".into(), "explore".into()], "any", 1, true, &|s| s == "sodium");
        assert_eq!(mods.len(), 8);
        assert_eq!(&mods[..3], &["lithium", "create", "emi"]);
        assert!(!mods.contains(&"jade".to_owned()) || mods.iter().filter(|m| *m == "jade").count() == 1);
    }

    #[test]
    fn levels_are_complete() {
        for (_, _, o) in LEVELS {
            assert_eq!(o.len(), 9);
        }
        assert_eq!(urlenc(r#"["a b"]"#), "%5B%22a%20b%22%5D");
    }
}
