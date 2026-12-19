//! Compatibilité entre mods : lit « depends » / « breaks » (fabric.mod.json) de tous les jars actifs
//! et corrige le dossier juste avant le lancement, quelle que soit l'origine des fichiers.
use serde_json::Value;
use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use crate::content::fabric_meta;
use crate::net::{self, client, download_all, Dl, Reporter};

const MR: &str = "https://api.modrinth.com/v2";

#[derive(Clone)]
struct Jar {
    path: PathBuf,
    id: String,
    version: String,
    meta: Value,
}

fn jar(p: &Path) -> Option<Jar> {
    let meta = fabric_meta(p)?;
    let id = meta["id"].as_str()?.to_owned();
    let version = meta["version"].as_str().unwrap_or("").to_owned();
    Some(Jar { path: p.to_path_buf(), id, version, meta })
}

fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn scan(dir: &Path) -> Vec<Jar> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.is_file() && name(p).ends_with(".jar") && !name(p).starts_with(".upd-"))
        .collect();
    files.sort();
    files.iter().filter_map(|p| jar(p)).collect()
}

/// (numéros, pré-version) ; les métadonnées après « + » sont ignorées, comme dans Fabric
fn parse(v: &str) -> Option<(Vec<u64>, Option<&str>)> {
    let base = v.split('+').next().unwrap_or("");
    let (core, pre) = match base.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (base, None),
    };
    let nums = core.split('.').map(|x| x.parse::<u64>().ok()).collect::<Option<Vec<_>>>()?;
    Some((nums, pre))
}

fn cmp_nums(a: &[u64], b: &[u64]) -> Ordering {
    (0..a.len().max(b.len()))
        .map(|i| a.get(i).unwrap_or(&0).cmp(b.get(i).unwrap_or(&0)))
        .find(|o| o.is_ne())
        .unwrap_or(Ordering::Equal)
}

fn cmp_pre(a: Option<&str>, b: Option<&str>) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, _) => Ordering::Greater,
        (_, None) => Ordering::Less,
        (Some(a), Some(b)) => {
            let (x, y): (Vec<&str>, Vec<&str>) = (a.split('.').collect(), b.split('.').collect());
            x.iter().zip(&y)
                .map(|(i, j)| match (i.parse::<u64>(), j.parse::<u64>()) {
                    (Ok(i), Ok(j)) => i.cmp(&j),
                    _ => i.cmp(j),
                })
                .find(|o| o.is_ne())
                .unwrap_or(x.len().cmp(&y.len()))
        }
    }
}

/// Un comparateur ; None = syntaxe non comprise (on ne conclut rien)
fn term(ver: &str, c: &str) -> Option<bool> {
    if c == "*" {
        return Some(true);
    }
    let (op, v) = [">=", "<=", ">", "<", "=", "~", "^"].iter()
        .find_map(|op| c.strip_prefix(op).map(|v| (*op, v)))
        .unwrap_or(("=", c));
    let (num, pre) = parse(ver)?;
    if let Some(prefix) = v.strip_suffix(".x").or_else(|| v.strip_suffix(".*")) {
        let (want, _) = parse(prefix)?;
        return (op == "=").then(|| num.len() >= want.len() && num[..want.len()] == want[..]);
    }
    let (want, wpre) = parse(v)?;
    let o = cmp_nums(&num, &want).then_with(|| cmp_pre(pre, wpre));
    Some(match op {
        ">=" => o.is_ge(),
        "<=" => o.is_le(),
        ">" => o.is_gt(),
        "<" => o.is_lt(),
        "~" => o.is_ge() && num.first() == want.first() && num.get(1).unwrap_or(&0) == want.get(1).unwrap_or(&0),
        "^" => o.is_ge() && num.first() == want.first(),
        _ => o.is_eq(),
    })
}

/// Plage Fabric : chaîne ou liste (= OU) ; les comparateurs séparés par un espace sont cumulés (ET)
fn in_range(ver: &str, spec: &Value) -> Option<bool> {
    let alts: Vec<&str> = match spec {
        Value::String(s) => vec![s.as_str()],
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
        _ => return None,
    };
    let mut unknown = alts.is_empty();
    for alt in alts {
        let r: Vec<Option<bool>> = alt.split_whitespace().map(|c| term(ver, c)).collect();
        if r.contains(&Some(false)) {
            continue;
        }
        if !r.is_empty() && r.iter().all(|x| *x == Some(true)) {
            return Some(true);
        }
        unknown = true;
    }
    if unknown { None } else { Some(false) }
}

fn breaks(a: &Jar, b: &Jar) -> bool {
    in_range(&b.version, &a.meta["breaks"][b.id.as_str()]) == Some(true)
}

fn unmet(a: &Jar, b: &Jar) -> bool {
    in_range(&b.version, &a.meta["depends"][b.id.as_str()]) == Some(false)
}

fn clashes(c: &Jar, others: &[Jar]) -> bool {
    others.iter()
        .filter(|o| o.path != c.path && o.id != c.id)
        .any(|o| breaks(c, o) || breaks(o, c) || unmet(c, o) || unmet(o, c))
}

/// Premier conflit : les deux mods en cause, celui qu'on essaie de remplacer en premier d'abord
fn first_conflict(mods: &[Jar]) -> Option<(Jar, Jar)> {
    for a in mods {
        for b in mods.iter().filter(|b| b.id != a.id) {
            if breaks(a, b) {
                return Some((a.clone(), b.clone()));
            }
            if unmet(a, b) {
                return Some((b.clone(), a.clone()));
            }
        }
    }
    None
}

/// Vrai si le jar `new` (qui remplacerait `old`) est compatible avec les mods actifs du dossier
pub(crate) fn compatible(new: &Path, dir: &Path, old: &Path) -> bool {
    let Some(c) = jar(new) else { return true };
    let others: Vec<Jar> = scan(dir).into_iter().filter(|o| o.path != old).collect();
    !clashes(&c, &others)
}

/// Vrai si un jar désactivé peut être réactivé : pas de doublon actif et aucun conflit
pub(crate) fn can_enable(f: &Path, dir: &Path) -> bool {
    let Some(c) = jar(f) else { return true };
    let others = scan(dir);
    !others.iter().any(|o| o.id == c.id) && !clashes(&c, &others)
}

/// Remplace `c` par une version Modrinth compatible avec tous les autres (stables d'abord)
async fn replace(c: &Jar, others: &[Jar], dir: &Path, mc: &str, lds: &[&str], rep: &Reporter) -> Option<String> {
    let sha = net::sha1_file(&c.path)?;
    let get = |url: String| async move { client().get(url).send().await.ok()?.error_for_status().ok()?.json::<Value>().await.ok() };
    let cur = get(format!("{MR}/version_file/{sha}?algorithm=sha1")).await?;
    let pid = cur["project_id"].as_str()?;
    let q = |l: &[&str]| l.iter().map(|x| format!("%22{x}%22")).collect::<Vec<_>>().join(",");
    let list = get(format!("{MR}/project/{pid}/version?loaders=%5B{}%5D&game_versions=%5B{}%5D", q(lds), q(&[mc]))).await?;
    let mut vs: Vec<&Value> = list.as_array()?.iter().collect();
    vs.sort_by_key(|v| v["version_type"] != "release");
    for v in vs.into_iter().take(10) {
        let Some(f) = v["files"].as_array().and_then(|a| a.iter().find(|f| f["primary"] == true).or(a.first())) else { continue };
        if f["hashes"]["sha1"].as_str() == Some(sha.as_str()) {
            continue;
        }
        let file = f["filename"].as_str().unwrap_or("").replace(['/', '\\'], "_");
        if !file.ends_with(".jar") {
            continue;
        }
        let tmp = dir.join(format!(".upd-{file}"));
        let dl = Dl::new(f["url"].as_str().unwrap_or(""), tmp.clone(), f["hashes"]["sha1"].as_str().map(str::to_owned), None);
        if download_all(vec![dl], rep, &file).await.is_err() {
            continue;
        }
        if jar(&tmp).is_some_and(|n| n.id == c.id && !clashes(&n, others)) {
            let dest = dir.join(&file);
            if std::fs::remove_file(&c.path).is_ok() && std::fs::rename(&tmp, &dest).is_ok() {
                return Some(file);
            }
        }
        let _ = std::fs::remove_file(&tmp);
    }
    None
}

#[derive(Default)]
pub(crate) struct Fixes {
    pub replaced: Vec<String>,
    pub disabled: Vec<String>,
}

fn disable(j: &Jar, dir: &Path, out: &mut Fixes) -> bool {
    let n = name(&j.path);
    if std::fs::rename(&j.path, dir.join(format!("{n}.disabled"))).is_err() {
        return false;
    }
    out.disabled.push(n);
    // les mods qui l'exigent ne peuvent plus se charger non plus
    for d in scan(dir).into_iter().filter(|d| !d.meta["depends"][j.id.as_str()].is_null()) {
        disable(&d, dir, out);
    }
    true
}

/// Corrige tous les conflits du dossier : remplacement si possible, sinon désactivation
pub(crate) async fn resolve(dir: &Path, mc: &str, lds: &[&str], rep: &Reporter) -> Fixes {
    let mut out = Fixes::default();
    for _ in 0..12 {
        let mods = scan(dir);
        let Some((first, second)) = first_conflict(&mods) else { break };
        rep.log(&format!("Conflit entre {} et {}", name(&first.path), name(&second.path)));
        let mut fixed = false;
        for c in [&first, &second] {
            let others: Vec<Jar> = mods.iter().filter(|o| o.path != c.path).cloned().collect();
            if let Some(new) = replace(c, &others, dir, mc, lds, rep).await {
                out.replaced.push(format!("{} -> {new}", name(&c.path)));
                fixed = true;
                break;
            }
        }
        if !fixed && !disable(&first, dir, &mut out) {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ranges() {
        assert_eq!(in_range("1.11.4+mc26.2", &json!("<=1.11.4")), Some(true));
        assert_eq!(in_range("1.11.5+mc26.2", &json!("<=1.11.4")), Some(false));
        assert_eq!(in_range("0.9.4-beta.1+mc26.2", &json!(["0.9.x"])), Some(true));
        assert_eq!(in_range("1.6.0-beta.1", &json!("<1.6.0-beta.2")), Some(true));
        assert_eq!(in_range("26.2.1", &json!("~26.2")), Some(true));
        assert_eq!(in_range("26.3", &json!("~26.2")), Some(false));
        assert_eq!(in_range("abc", &json!(">=1.0")), None);
    }

    /// SOLVARIX_TEST_MODS = copie d'un dossier mods réel (réseau requis)
    #[tokio::test]
    #[ignore]
    async fn real_folder() {
        let dir = PathBuf::from(std::env::var("SOLVARIX_TEST_MODS").unwrap());
        let f = resolve(&dir, "26.2", &["fabric"], &Reporter::headless()).await;
        println!("remplacés={:?} désactivés={:?}", f.replaced, f.disabled);
        assert!(first_conflict(&scan(&dir)).is_none());
        for j in scan(&dir).iter().filter(|j| j.id == "sodium" || j.id == "iris") {
            println!("actif : {} {}", j.id, j.version);
        }
    }

    /// Les mises à jour automatiques ne doivent pas ramener un mod incompatible (même dossier que ci-dessus)
    #[tokio::test]
    #[ignore]
    async fn updaters_keep_folder_compatible() {
        let dir = PathBuf::from(std::env::var("SOLVARIX_TEST_MODS").unwrap());
        let cfg = crate::config::Config::load();
        let inst = cfg.instances.iter().find(|i| i.name == "Mon instance").unwrap();
        let rep = Reporter::headless();
        resolve(&dir, "26.2", &["fabric"], &rep).await;
        let content = dir.parent().unwrap();
        let mr = crate::content::mr_update_all("mod", inst, content, &rep).await.unwrap();
        let cf = crate::curseforge::update_all("mod", inst, content, &crate::curseforge::key(&cfg), &rep).await;
        println!("modrinth={mr:?} curseforge={cf:?}");
        for j in scan(&dir).iter().filter(|j| j.id == "sodium" || j.id == "iris") {
            println!("actif : {} {}", j.id, j.version);
        }
        assert!(first_conflict(&scan(&dir)).is_none());
    }
}
