//! Docteur Solvarix (diagnostic de crash en un clic), Rang solaire (XP, série, succès) et statistiques de jeu.
//! Portage de solvarix_wow.py (hors serveurs) et solvarix_stats.py. Les données restent dans config.json au format Python :
//! par instance `playtime` (s), `sessions`, `last` (horodatage) ; à la racine `days`, `best_session`, `best_streak`,
//! `night`, `badges`, `level`.
use chrono::{NaiveDate, Timelike};
use regex::Regex;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::config::{self, Config};
use crate::{err, AppState, Res};

fn re(s: &str) -> Regex {
    Regex::new(s).expect("regex")
}

/// Retire les jetons de connexion avant toute copie / partage
pub fn redact(s: &str) -> String {
    static R: OnceLock<[Regex; 3]> = OnceLock::new();
    let r = R.get_or_init(|| [
        re(r"eyJ[A-Za-z0-9_\-]{10,}\.[A-Za-z0-9_\-\.]+"),
        re(r"(--accessToken\s+)\S+"),
        re(r"(?i)((?:access)?token|session)([=:]\s*)\S{24,}"),
    ]);
    let s = r[0].replace_all(s, "<token>");
    let s = r[1].replace_all(&s, "${1}<token>");
    r[2].replace_all(&s, "${1}${2}<token>").into_owned()
}

fn tail(s: &str, n: usize) -> &str {
    let len = s.chars().count();
    if len <= n {
        return s;
    }
    let idx = s.char_indices().nth(len - n).map(|(i, _)| i).unwrap_or(0);
    &s[idx..]
}

//  RANG SOLAIRE : XP, niveaux, série de jours, succès
pub const TITLES: &[&str] = &["Étincelle", "Lueur", "Aube", "Rayon", "Éclat", "Flamme", "Aurore", "Couronne", "Éruption",
    "Soleil", "Supernova", "Quasar", "Galaxie", "Univers"];

/// (id, nom, description)
pub const BADGES: &[(&str, &str, &str)] = &[
    ("spark", "Première étincelle", "Termine ta première session de jeu."),
    ("s25", "Habitué", "25 sessions de jeu."),
    ("h10", "10 heures", "10 heures de jeu au total."),
    ("h50", "50 heures", "50 heures de jeu au total."),
    ("h100", "100 heures", "100 heures de jeu au total."),
    ("marathon", "Marathonien", "Une session de plus de 3 heures."),
    ("st3", "Série de 3 jours", "Joue 3 jours de suite."),
    ("st7", "Semaine solaire", "Joue 7 jours de suite."),
    ("owl", "Oiseau de nuit", "Lance une partie entre minuit et 5 h."),
    ("explorer", "Explorateur", "Crée 3 instances ou plus."),
];

fn num(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

/// (xp, secondes de jeu, sessions) : 1 minute = 1 XP, 1 session = 25 XP
pub fn xp_of(c: &Config) -> (i64, i64, i64) {
    let sec: i64 = c.instances.iter().map(|i| num(i.extra.get("playtime")).max(0)).sum();
    let ns: i64 = c.instances.iter().map(|i| num(i.extra.get("sessions")).max(0)).sum();
    (sec / 60 + 25 * ns, sec, ns)
}

/// (niveau, XP du début du niveau, XP du niveau suivant) : niveau n à partir de 40·(n-1)² XP
pub fn level_info(xp: i64) -> (i64, i64, i64) {
    let x = xp.max(0);
    let mut lv = ((x as f64 / 40.0).sqrt()) as i64 + 1;
    while 40 * (lv - 1) * (lv - 1) > x { lv -= 1; }
    while 40 * lv * lv <= x { lv += 1; }
    (lv, 40 * (lv - 1) * (lv - 1), 40 * lv * lv)
}

pub fn title_of(lv: i64) -> &'static str {
    TITLES[(lv.clamp(1, TITLES.len() as i64) - 1) as usize]
}

/// Jours consécutifs joués jusqu'à aujourd'hui (ou hier si on n'a pas encore joué aujourd'hui)
pub fn streak_at(days: &HashSet<String>, today: NaiveDate) -> i64 {
    let mut d = today;
    if !days.contains(&d.format("%Y-%m-%d").to_string()) {
        d = d.pred_opt().unwrap_or(d);
    }
    let mut n = 0;
    while days.contains(&d.format("%Y-%m-%d").to_string()) {
        n += 1;
        d = match d.pred_opt() { Some(p) => p, None => break };
    }
    n
}

fn days_of(c: &Config) -> HashSet<String> {
    c.extra.get("days").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
}

fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

pub fn unlocked(c: &Config) -> HashSet<&'static str> {
    let (_, s, n) = xp_of(c);
    let x = &c.extra;
    let ok = |id: &str| match id {
        "spark" => n >= 1,
        "s25" => n >= 25,
        "h10" => s >= 36000,
        "h50" => s >= 180000,
        "h100" => s >= 360000,
        "marathon" => num(x.get("best_session")) >= 10800,
        "st3" => num(x.get("best_streak")) >= 3,
        "st7" => num(x.get("best_streak")) >= 7,
        "owl" => x.get("night").and_then(Value::as_bool).unwrap_or(false),
        "explorer" => c.instances.len() >= 3,
        _ => false,
    };
    BADGES.iter().map(|b| b.0).filter(|id| ok(id)).collect()
}

/// Fin de session (comme on_session_end) : compteurs de l'instance, série, records, succès.
/// Retourne (nouveaux succès, nouveau niveau s'il a augmenté).
pub fn on_session_end(c: &mut Config, name: &str, dur: i64, started: chrono::DateTime<chrono::Local>, now: chrono::DateTime<chrono::Local>) -> (Vec<&'static str>, Option<i64>) {
    if let Some(i) = c.find_mut(name) {
        let pt = num(i.extra.get("playtime")) + dur;
        let ns = num(i.extra.get("sessions")) + 1;
        i.extra.insert("playtime".into(), json!(pt));
        i.extra.insert("sessions".into(), json!(ns));
        i.extra.insert("last".into(), json!(now.timestamp()));
    }
    let x = &mut c.extra;
    let day = now.date_naive().format("%Y-%m-%d").to_string();
    let mut days: Vec<Value> = x.get("days").and_then(Value::as_array).cloned().unwrap_or_default();
    if !days.iter().any(|d| d.as_str() == Some(&day)) {
        days.push(json!(day));
    }
    let cut = days.len().saturating_sub(400);
    days.drain(..cut);
    x.insert("days".into(), Value::Array(days));
    x.insert("best_session".into(), json!(num(x.get("best_session")).max(dur)));
    if started.hour() < 5 {
        x.insert("night".into(), json!(true));
    }
    let st = streak_at(&days_of(c), now.date_naive());
    let x = &mut c.extra;
    x.insert("best_streak".into(), json!(num(x.get("best_streak")).max(st)));
    let before: HashSet<String> = x.get("badges").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    let now_set = unlocked(c);
    let new: Vec<&'static str> = BADGES.iter().map(|b| b.0).filter(|id| now_set.contains(id) && !before.contains(*id)).collect();
    let mut all: Vec<String> = before.into_iter().chain(now_set.iter().map(|s| s.to_string())).collect::<HashSet<_>>().into_iter().collect();
    all.sort();
    let lv = level_info(xp_of(c).0).0;
    let x = &mut c.extra;
    let old = x.get("level").filter(|v| !v.is_null()).map(|v| num(Some(v)));
    x.insert("badges".into(), json!(all));
    x.insert("level".into(), json!(lv));
    (new, old.filter(|o| lv > *o).map(|_| lv))
}

fn rank_json(c: &Config) -> Value {
    let (xp, sec, ns) = xp_of(c);
    let (lv, lo, hi) = level_info(xp);
    let s = streak_at(&days_of(c), today());
    let have: HashSet<String> = unlocked(c).into_iter().map(str::to_owned)
        .chain(c.extra.get("badges").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned)).collect();
    json!({
        "xp": xp, "sec": sec, "sessions": ns, "level": lv, "lo": lo, "hi": hi, "title": title_of(lv),
        "streak": s, "best_streak": num(c.extra.get("best_streak")).max(s),
        "badges": BADGES.iter().map(|(id, n, d)| json!({"id": id, "name": n, "desc": d, "have": have.contains(*id)})).collect::<Vec<_>>(),
    })
}

/// Page Statistiques : temps de jeu et lancements par instance + rang solaire
#[tauri::command]
pub fn stats_info(state: State<AppState>) -> Value {
    let c = state.cfg();
    let mut rows: Vec<Value> = c.instances.iter().map(|i| json!({
        "name": i.name, "mc_version": i.mc_version, "loader": i.loader,
        "sec": num(i.extra.get("playtime")).max(0), "sessions": num(i.extra.get("sessions")).max(0), "last": num(i.extra.get("last")),
    })).collect();
    rows.sort_by_key(|r| -r["sec"].as_i64().unwrap_or(0));
    let top = rows.iter().find(|r| r["sec"].as_i64().unwrap_or(0) > 0).map(|r| r["name"].clone()).unwrap_or(Value::Null);
    json!({"rows": rows, "instances": c.instances.len(), "top": top, "rank": rank_json(&c)})
}

/// Enveloppe `launch::run` dans play_flow : mesure la session, l'enregistre et prévient l'interface (« session-end »)
pub async fn track_session<F: Future<Output = anyhow::Result<i32>>>(app: &AppHandle, name: &str, run: F) -> anyhow::Result<i32> {
    let t0 = chrono::Local::now();
    let r = run.await;
    if let Ok(code) = &r {
        let now = chrono::Local::now();
        let dur = (now - t0).num_seconds();
        let st = app.state::<AppState>();
        let mut payload = json!({"name": name, "code": code, "t0": t0.timestamp(), "dur": dur});
        if dur > 0 {
            if let Ok((new, lvl)) = st.edit(|c| on_session_end(c, name, dur, t0, now)) {
                let c = st.cfg();
                payload["total"] = json!(c.find(name).map(|i| num(i.extra.get("playtime"))).unwrap_or(0));
                payload["badges"] = json!(new.iter().filter_map(|id| BADGES.iter().find(|b| b.0 == *id)).map(|b| b.1).collect::<Vec<_>>());
                payload["level"] = json!(lvl.map(|l| json!({"level": l, "title": title_of(l)})));
            }
        }
        let _ = app.emit("session-end", payload);
    }
    r
}

//  DOCTEUR SOLVARIX : lit les logs / crash-reports et explique en clair, avec des correctifs en un clic
/// Les textes sont en segments : le français à traduire (Solvarix.t) et les valeurs, recollés par l'interface
#[derive(Serialize, Clone, Debug)]
pub struct Action {
    pub label: Vec<String>,
    /// ram (arg = Mo), goto (arg = page[:onglet]), disable (arg = fichier du mod), login, folder (arg = sous-dossier)
    pub kind: &'static str,
    pub arg: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct Finding {
    pub title: String,
    pub detail: Vec<String>,
    pub actions: Vec<Action>,
    pub generic: bool,
}

impl Finding {
    pub fn detail_text(&self) -> String {
        self.detail.concat()
    }
}

fn s(x: impl Into<String>) -> String {
    x.into()
}

fn act(label: &[&str], kind: &'static str, arg: impl Into<String>) -> Action {
    Action { label: label.iter().map(|x| x.to_string()).collect(), kind, arg: arg.into() }
}

const CORE: &[&str] = &["minecraft", "java", "fabricloader", "fabric", "forge", "neoforge", "quilt_loader", "mixinextras"];

/// Règles de solvarix_wow.diagnose. `find_jars(ids)` -> [(id, fichier .jar)] des mods présents qui correspondent.
pub fn diagnose(text: &str, ram: u32, total_mb: u64, microsoft: bool, find_jars: &dyn Fn(&[String]) -> Vec<(String, String)>) -> Vec<Finding> {
    let mut f: Vec<Finding> = Vec::new();
    let mut add = |title: &str, detail: Vec<String>, actions: Vec<Action>, generic: bool| {
        f.push(Finding { title: title.into(), detail, actions, generic });
    };
    let ram = ram as u64;
    if re(r"OutOfMemoryError|Java heap space|GC overhead limit exceeded").is_match(text) {
        let cap = if total_mb > 0 { total_mb * 3 / 4 / 512 * 512 } else { ram + 2048 };
        let new = (ram + 2048).min(cap);
        let d = vec![s("Minecraft a manqué de mémoire. Il utilisait"), format!(" {ram} Mo.")];
        if new > ram {
            add("Pas assez de RAM", d, vec![act(&["Passer la RAM à", &format!(" {new} Mo")], "ram", new.to_string())], false);
        } else {
            let mut d = d;
            d.push(" ".into());
            d.push(s("Tu es déjà près du maximum utilisable : retire des mods gourmands ou baisse la distance d'affichage."));
            add("Pas assez de RAM", d, vec![], false);
        }
    }
    if re(r"Could not reserve enough space|Invalid maximum heap size|Too small maximum heap").is_match(text) {
        let new = if total_mb > 0 { 1024.max(total_mb / 2 / 512 * 512) } else { 2048 };
        add("Trop de RAM demandée", vec![s("Java n'a pas pu réserver la mémoire demandée ("), format!("{ram} Mo).")],
            vec![act(&["Passer la RAM à", &format!(" {new} Mo")], "ram", new.to_string())], false);
    }
    if re(r"UnsupportedClassVersionError|compiled by a more recent version of the Java Runtime|requires Java (\d+)").is_match(text) {
        add("Mauvaise version de Java",
            vec![s("Ce Minecraft ou l'un de ses mods demande une version de Java plus récente que celle utilisée. Regarde les profils JVM de l'instance.")],
            vec![act(&["Ouvrir les configurations"], "goto", "instances")], false);
    }
    let rx_miss = re(r"[Mm]od '([^']*)' \(([\w\-.]+)\)[^\n]*?requires[^\n]*?[Mm]od '([^']*)' \(([\w\-.]+)\)[^\n]*?which is missing");
    let mut need: Vec<String> = rx_miss.captures_iter(text).map(|c| format!("{} ({})", &c[3], &c[4])).collect::<HashSet<_>>().into_iter().collect();
    need.sort();
    let miss = !need.is_empty();
    if miss {
        let list = need.iter().take(6).cloned().collect::<Vec<_>>().join(", ");
        add("Dépendance manquante", vec![s("Il manque :"), format!(" {list}. "), s("Installe-les depuis l'onglet Mods.")],
            vec![act(&["Ouvrir l'onglet Mods"], "goto", "content:mod")], false);
    }
    let mut ids: Vec<String> = Vec::new();
    for rx in [r"provided by '([\w\-.]+)'", r"Mixin apply for mod ([\w\-.]+) failed", r"[Mm]od '[^']*' \(([\w\-.]+)\)",
               r"Suspected Mods?:\s*\n\s*[^\n(]*\(([\w\-.]+)\)"] {
        for c in re(rx).captures_iter(text) {
            let x = c[1].to_owned();
            if !ids.contains(&x) && !CORE.contains(&x.to_lowercase().as_str()) && !x.starts_with("fabric-") {
                ids.push(x);
            }
        }
    }
    if !ids.is_empty() && !miss {
        let jars = find_jars(&ids[..ids.len().min(8)]);
        if !jars.is_empty() {
            let acts = jars.iter().take(3).map(|(_, file)| {
                let short: String = file.chars().take(34).collect();
                act(&["Désactiver", &format!(" {short}")], "disable", file.clone())
            }).collect();
            let names = jars.iter().take(5).map(|(i, _)| i.as_str()).collect::<Vec<_>>().join(", ");
            add("Un mod semble en cause", vec![s("Mod(s) cité(s) dans l'erreur :"), format!(" {names}. "), s("Le désactiver est réversible.")], acts, false);
        }
    }
    if re(r"GLFW error \d+|Pixel format not accepted|Failed to create (?:the )?window|ig\d+icd\d*\.dll|nvoglv\d+\.dll|atio6axx\.dll|nvwgf2um").is_match(text) {
        add("Problème de carte graphique",
            vec![s("Le crash vient du pilote graphique. Mets à jour ton pilote (NVIDIA / AMD / Intel) et essaie sans shader.")],
            vec![act(&["Ouvrir les shaders"], "goto", "content:shader")], false);
    }
    if re(r"Invalid session|Failed to verify username|authentication servers are down|Bad login").is_match(text) {
        let acts = if microsoft { vec![act(&["Se reconnecter"], "login", "")] } else { vec![] };
        add("Session expirée", vec![s("Ton compte n'a pas pu être vérifié. Reconnecte-toi puis relance.")], acts, false);
    }
    if re(r"AccessDeniedException|used by another process").is_match(text) {
        add("Fichier verrouillé",
            vec![s("Un fichier du jeu est utilisé par un autre programme (antivirus, autre launcher, instance déjà ouverte).")],
            vec![act(&["Ouvrir le dossier du jeu"], "folder", "")], false);
    }
    if re(r"hs_err_pid|EXCEPTION_ACCESS_VIOLATION|SIGSEGV").is_match(text) && !f.iter().any(|x| x.title.contains("graphique")) {
        f.push(Finding {
            title: "Crash natif de Java".into(),
            detail: vec![s("La JVM elle-même a planté (souvent pilote, antivirus ou mod natif). Un fichier hs_err est dans le dossier du jeu.")],
            actions: vec![act(&["Ouvrir le dossier du jeu"], "folder", "")],
            generic: false,
        });
    }
    if f.is_empty() {
        let rx = re(r"Caused by:|Exception|Error");
        let last = text.lines().rev().find(|l| rx.is_match(l)).map(str::trim).unwrap_or("");
        let detail = if last.is_empty() {
            vec![s("Je n'ai pas trouvé de cause connue. Copie le rapport pour le partager.")]
        } else {
            vec![s("Dernière erreur trouvée :"), format!("\n{}", redact(last).chars().take(240).collect::<String>())]
        };
        f.push(Finding { title: "Cause non identifiée".into(), detail, actions: vec![], generic: true });
    }
    f
}

/// Identifiant d'un mod Fabric / Quilt (fabric.mod.json, quilt.mod.json)
pub fn jar_id(p: &Path) -> Option<String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(p).ok()?).ok()?;
    let read = |z: &mut zip::ZipArchive<std::fs::File>, n: &str| -> Option<String> {
        let mut f = z.by_name(n).ok()?;
        let mut b = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut b).ok()?;
        Some(String::from_utf8_lossy(&b).into_owned())
    };
    let id_in = |txt: &str, quilt: bool| -> Option<String> {
        let v: Option<Value> = serde_json::from_str(txt).ok();
        let got = v.and_then(|v| if quilt { v["quilt_loader"]["id"].as_str().map(str::to_owned) } else { v["id"].as_str().map(str::to_owned) });
        // fabric.mod.json mal formé (caractères de contrôle...) : on cherche "id" directement
        got.or_else(|| re(r#""id"\s*:\s*"([^"]+)""#).captures(txt).map(|c| c[1].to_owned()))
    };
    if let Some(t) = read(&mut z, "fabric.mod.json") {
        return id_in(&t, false);
    }
    read(&mut z, "quilt.mod.json").and_then(|t| id_in(&t, true))
}

pub fn find_jars(gd: &Path, ids: &[String]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for e in std::fs::read_dir(gd.join("mods")).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".jar") {
            continue;
        }
        let jid = jar_id(&e.path());
        let nm = name.to_lowercase();
        for i in ids {
            if out.iter().any(|(k, _)| k == i) {
                continue;
            }
            if jid.as_deref() == Some(i.as_str()) || (i.chars().count() > 3 && nm.contains(&i.to_lowercase())) {
                out.push((i.clone(), name.clone()));
            }
        }
    }
    out
}

/// Console + dernier crash-report, hs_err et latest.log postérieurs au lancement (t0)
fn gather(gd: &Path, console: &str, t0: f64) -> String {
    let mut parts = vec![tail(console, 120_000).to_owned()];
    let files: [(&str, fn(&str) -> bool); 3] = [
        ("crash-reports", |n| n.ends_with(".txt")),
        (".", |n| n.starts_with("hs_err_pid") && n.ends_with(".log")),
        ("logs", |n| n == "latest.log"),
    ];
    for (sub, ok) in files {
        let newest = std::fs::read_dir(gd.join(sub)).into_iter().flatten().flatten()
            .filter(|e| ok(&e.file_name().to_string_lossy()))
            .filter_map(|e| { let t = mtime_f(&e.path()); (t >= t0 - 5.0).then_some((t, e.path())) })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, p)) = newest {
            if let Ok(b) = std::fs::read(&p) {
                let txt = String::from_utf8_lossy(&b);
                parts.push(format!("\n==== {} ====\n{}", p.file_name().unwrap_or_default().to_string_lossy(), tail(&txt, 60_000)));
            }
        }
    }
    parts.join("\n")
}

fn mtime_f(p: &Path) -> f64 {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

pub fn build_report(inst: &config::Instance, text: &str, f: &[Finding], code: Option<i32>) -> String {
    let mut l = vec![
        format!("Solvarix {} (Rust)", config::VERSION),
        format!("Instance : {} | MC {} | {} | RAM {} Mo | code {}", inst.name, inst.mc_version, inst.loader, inst.ram,
                code.map(|c| c.to_string()).unwrap_or_else(|| "?".into())),
        String::new(),
    ];
    l.extend(f.iter().map(|x| format!("- {} : {}", x.title, x.detail_text().replace('\n', " "))));
    l.push(String::new());
    l.push("--- dernières lignes ---".into());
    let lines: Vec<&str> = text.lines().collect();
    l.extend(lines[lines.len().saturating_sub(120)..].iter().map(|x| x.to_string()));
    redact(&l.join("\n"))
}

/// Analyse le dernier lancement de l'instance. `t0` = début de la partie (secondes Unix) ; absent = analyse
/// à la demande : on prend les fichiers de la dernière partie (depuis latest.log).
#[tauri::command]
pub async fn doctor_run(state: State<'_, AppState>, name: String, console: String, t0: Option<f64>, code: Option<i32>) -> Res<Value> {
    let (c, inst, gd) = crate::tools::ctx(&state, &name)?;
    let microsoft = c.account.mode == "microsoft";
    tokio::task::spawn_blocking(move || {
        let t0 = t0.unwrap_or_else(|| { let t = mtime_f(&gd.join("logs").join("latest.log")); if t > 0.0 { t - 3600.0 } else { 0.0 } });
        let text = gather(&gd, &console, t0);
        let gd2: PathBuf = gd.clone();
        let f = diagnose(&text, inst.ram, config::total_ram_mb(), microsoft, &|ids| find_jars(&gd2, ids));
        let report = build_report(&inst, &text, &f, code);
        json!({"findings": f, "report": report, "code": code, "empty": text.trim().is_empty()})
    }).await.map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Instance;
    use chrono::TimeZone;

    fn ymd(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn cfg_with(pt: &[(i64, i64)]) -> Config {
        let mut c = Config::default();
        for (k, (sec, ns)) in pt.iter().enumerate() {
            let mut i = Instance { name: format!("i{k}"), ..Default::default() };
            i.extra.insert("playtime".into(), json!(sec));
            i.extra.insert("sessions".into(), json!(ns));
            c.instances.push(i);
        }
        c
    }

    #[test]
    fn xp_and_levels() {
        let c = cfg_with(&[(3600, 2), (1800, 1)]);
        assert_eq!(xp_of(&c), (90 + 75, 5400, 3));
        assert_eq!(level_info(0), (1, 0, 40));
        assert_eq!(level_info(39), (1, 0, 40));
        assert_eq!(level_info(40), (2, 40, 160));
        assert_eq!(level_info(159), (2, 40, 160));
        assert_eq!(level_info(160), (3, 160, 360));
        assert_eq!(level_info(-5).0, 1);
        assert_eq!(title_of(1), "Étincelle");
        assert_eq!(title_of(99), "Univers");
        // valeurs écrites en flottant ou en texte par d'anciennes versions
        let mut c = cfg_with(&[(0, 0)]);
        c.instances[0].extra.insert("playtime".into(), json!(120.7));
        c.instances[0].extra.insert("sessions".into(), json!("2"));
        assert_eq!(xp_of(&c), (2 + 50, 120, 2));
    }

    #[test]
    fn streaks() {
        let set = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<HashSet<_>>();
        let d = set(&["2026-11-05", "2026-11-06", "2026-11-07"]);
        assert_eq!(streak_at(&d, ymd(2026, 11, 7)), 3);
        assert_eq!(streak_at(&d, ymd(2026, 11, 8)), 3); // pas encore joué aujourd'hui : la série tient
        assert_eq!(streak_at(&d, ymd(2026, 11, 9)), 0);
        assert_eq!(streak_at(&set(&["2026-02-28", "2026-03-01"]), ymd(2026, 3, 1)), 2);
        assert_eq!(streak_at(&set(&[]), ymd(2026, 3, 1)), 0);
    }

    #[test]
    fn session_end_updates_records_and_badges() {
        let mut c = cfg_with(&[(0, 0), (0, 0), (0, 0)]);
        let t = |d: u32, h: u32| chrono::Local.with_ymd_and_hms(2026, 11, d, h, 0, 0).unwrap();
        let (new, lvl) = on_session_end(&mut c, "i0", 3 * 3600 + 60, t(5, 2), t(5, 5));
        assert!(new.contains(&"spark") && new.contains(&"marathon") && new.contains(&"owl") && new.contains(&"explorer"));
        assert_eq!(lvl, None); // pas de niveau enregistré avant : pas d'annonce
        assert_eq!(num(c.instances[0].extra.get("sessions")), 1);
        assert_eq!(num(c.instances[0].extra.get("playtime")), 10860);
        on_session_end(&mut c, "i0", 60, t(6, 20), t(6, 21));
        let (new, lvl) = on_session_end(&mut c, "i1", 600, t(7, 20), t(7, 21));
        assert_eq!(new, vec!["st3"]);
        assert_eq!(num(c.extra.get("best_streak")), 3);
        assert_eq!(c.extra["days"].as_array().unwrap().len(), 3);
        assert!(lvl.is_none() || lvl.unwrap() >= 2);
        // XP : 10860+60+600 s = 192 min + 3 sessions * 25 = 267 -> niveau 3
        assert_eq!(num(c.extra.get("level")), 3);
    }

    fn no_jars(_: &[String]) -> Vec<(String, String)> {
        vec![]
    }

    fn titles(f: &[Finding]) -> Vec<&str> {
        f.iter().map(|x| x.title.as_str()).collect()
    }

    #[test]
    fn doctor_memory() {
        let f = diagnose("java.lang.OutOfMemoryError: Java heap space", 4096, 16384, false, &no_jars);
        assert_eq!(titles(&f), vec!["Pas assez de RAM"]);
        assert_eq!(f[0].actions[0].kind, "ram");
        assert_eq!(f[0].actions[0].arg, "6144");
        // déjà au maximum (75 % de 8 Go = 6144)
        let f = diagnose("GC overhead limit exceeded", 6144, 8192, false, &no_jars);
        assert!(f[0].actions.is_empty() && f[0].detail_text().contains("maximum"));
        let f = diagnose("Error occurred during initialization of VM\nCould not reserve enough space for 16777216KB object heap", 16384, 8192, false, &no_jars);
        assert_eq!(titles(&f), vec!["Trop de RAM demandée"]);
        assert_eq!(f[0].actions[0].arg, "4096");
    }

    #[test]
    fn doctor_java_gpu_session_native() {
        let f = diagnose("java.lang.UnsupportedClassVersionError: net/minecraft/client/main/Main has been compiled by a more recent version of the Java Runtime", 4096, 8192, false, &no_jars);
        assert_eq!(titles(&f), vec!["Mauvaise version de Java"]);
        let f = diagnose("GLFW error 65542: WGL: The driver does not appear to support OpenGL\n# Problematic frame:\n# C  [atio6axx.dll+0x1234]\nhs_err_pid1234.log", 4096, 8192, false, &no_jars);
        assert_eq!(titles(&f), vec!["Problème de carte graphique"]); // pas de « crash natif » en double
        let f = diagnose("Failed to verify username!", 4096, 8192, true, &no_jars);
        assert_eq!(f[0].actions[0].kind, "login");
        let f = diagnose("# EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x00007ff", 4096, 8192, false, &no_jars);
        assert_eq!(titles(&f), vec!["Crash natif de Java"]);
        let f = diagnose("java.nio.file.AccessDeniedException: C:\\x\\mods\\a.jar", 4096, 8192, false, &no_jars);
        assert_eq!(titles(&f), vec!["Fichier verrouillé"]);
    }

    #[test]
    fn doctor_missing_dependency() {
        let log = "net.fabricmc.loader.impl.FormattedException: Mod resolution encountered an incompatible mod set!\n\
                   A potential solution has been determined:\n\
                   \t - Mod 'Sodium Extra' (sodium-extra) 0.5.4 requires any version of mod 'Sodium' (sodium), which is missing!\n\
                   \t - Mod 'Iris' (iris) 1.7 requires version 0.5 of mod 'Sodium' (sodium), which is missing!";
        let f = diagnose(log, 4096, 8192, false, &|_| vec![("iris".into(), "iris.jar".into())]);
        assert_eq!(titles(&f), vec!["Dépendance manquante"]); // pas de « mod en cause » quand il manque une dépendance
        assert_eq!(f[0].detail_text(), "Il manque : Sodium (sodium). Installe-les depuis l'onglet Mods.");
    }

    #[test]
    fn doctor_culprit_mod() {
        let log = "Caused by: org.spongepowered.asm.mixin.transformer.throwables.MixinTransformerError: An unexpected critical error was encountered\n\
                   Caused by: org.spongepowered.asm.mixin.throwables.MixinApplyError: Mixin [badmod.mixins.json:MixinFoo] from phase [DEFAULT] in config [badmod.mixins.json] FAILED during APPLY\n\
                   Mixin apply for mod badmod failed badmod.mixins.json:MixinFoo from mod badmod\n\
                   Suspected Mods:\n\tCool Mod (coolmod)\n\tMinecraft (minecraft)";
        let seen = std::cell::RefCell::new(Vec::new());
        let f = diagnose(log, 4096, 8192, false, &|ids| {
            seen.borrow_mut().extend_from_slice(ids);
            vec![("badmod".into(), "BadMod-1.0.jar".into()), ("coolmod".into(), "coolmod-fabric-2.jar".into())]
        });
        assert_eq!(*seen.borrow(), vec!["badmod".to_string(), "coolmod".into()]); // minecraft ignoré
        assert_eq!(titles(&f), vec!["Un mod semble en cause"]);
        assert_eq!(f[0].actions.len(), 2);
        assert_eq!((f[0].actions[0].kind, f[0].actions[0].arg.as_str()), ("disable", "BadMod-1.0.jar"));
        // aucun .jar trouvé : cause non identifiée, avec la dernière erreur
        let f = diagnose(log, 4096, 8192, false, &no_jars);
        assert!(f[0].generic && f[0].detail_text().starts_with("Dernière erreur trouvée :\nCaused by: org.spongepowered.asm.mixin.throwables.MixinApplyError"));
    }

    #[test]
    fn doctor_unknown_and_redaction() {
        let f = diagnose("tout va bien", 4096, 8192, false, &no_jars);
        assert!(f[0].generic && f[0].detail_text().contains("pas trouvé de cause"));
        let t = redact("--accessToken eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.abc --uuid x\naccessToken=abcdefghijklmnopqrstuvwxyz0123");
        assert!(!t.contains("eyJ") && !t.contains("abcdefghijklmnop"), "{t}");
        assert!(t.contains("--accessToken <token>"));
    }

    #[test]
    fn jar_ids() {
        let d = std::env::temp_dir().join(format!("solvarix_jar_{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(d.join("mods")).unwrap();
        let mk = |name: &str, entry: &str, body: &str| {
            let mut z = zip::ZipWriter::new(std::fs::File::create(d.join("mods").join(name)).unwrap());
            z.start_file(entry, zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut z, body.as_bytes()).unwrap();
            z.finish().unwrap();
        };
        mk("a-1.0.jar", "fabric.mod.json", r#"{"schemaVersion":1,"id":"sodium","name":"x"}"#);
        mk("b.jar", "quilt.mod.json", r#"{"quilt_loader":{"id":"qsl"}}"#);
        mk("lithium-fabric-0.12.jar", "META-INF/MANIFEST.MF", "x");
        assert_eq!(jar_id(&d.join("mods/a-1.0.jar")).as_deref(), Some("sodium"));
        assert_eq!(jar_id(&d.join("mods/b.jar")).as_deref(), Some("qsl"));
        let mut got = find_jars(&d, &["sodium".into(), "lithium".into(), "qsl".into(), "abc".into()]);
        got.sort();
        assert_eq!(got, vec![("lithium".to_string(), "lithium-fabric-0.12.jar".to_string()), ("qsl".into(), "b.jar".into()), ("sodium".into(), "a-1.0.jar".into())]);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn log_tail() {
        assert_eq!(tail("héllo", 3), "llo");
        assert_eq!(tail("ab", 5), "ab");
    }
}
