//! Paladium et serveurs moddés qui imposent leur propre launcher (Windows).
//! Paladium charge ses mods (.pala, format privé) et se met à jour lui-même via son launcher officiel : on ne peut pas faire tourner
//! le jeu avec un autre moteur. Solvarix le pilote donc : installation en un clic du launcher officiel, ouverture, et surveillance
//! des fichiers du jeu pour signaler toute mise à jour. On peut aussi ajouter d'autres serveurs (nom + .exe de leur launcher).
//! Le launcher s'ouvre dans sa propre fenêtre, à côté de Solvarix (voir le rapport : l'incorporation Win32 dans une WebView est
//! trop fragile).
use anyhow::{anyhow, bail, Result};
use futures::StreamExt;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, State};

use crate::net::client;
use crate::{err, AppState, Res};

const SETUP_URL: &str = "https://download.paladium-pvp.fr/games/launcher/Paladium%20Games%20Launcher.exe";
static INSTALLING: AtomicBool = AtomicBool::new(false);

/// (exe du launcher officiel, dossier de jeu .paladium). None si Paladium n'est pas installé (ou hors Windows).
pub fn find() -> Option<(Option<PathBuf>, Option<PathBuf>)> {
    if !cfg!(windows) {
        return None;
    }
    let la = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let ap = PathBuf::from(std::env::var_os("APPDATA")?);
    let exe = [la.join("Programs/Paladium Games Launcher/Paladium Games Launcher.exe"), ap.join("paladium-games/Paladium Games Launcher.exe")]
        .into_iter().find(|p| p.is_file());
    let gd = Some(ap.join(".paladium")).filter(|p| p.is_dir());
    if exe.is_none() && gd.is_none() {
        return None;
    }
    Some((exe, gd))
}

/// État des fichiers du jeu (même calcul que la version Python, pour garder la signature enregistrée)
pub struct Snapshot {
    pub sig: String,
    /// "sous-dossier/chemin" -> (taille, mtime en secondes)
    pub files: BTreeMap<String, (u64, i64)>,
    pub mods: usize,
    pub size: u64,
    pub newest: i64,
}

fn walk(base: &Path, rel: &str, out: &mut Vec<(String, std::fs::Metadata)>) {
    for e in std::fs::read_dir(base).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let r = format!("{rel}/{name}");
        match e.metadata() {
            Ok(m) if m.is_dir() => walk(&e.path(), &r, out),
            Ok(m) if m.is_file() => out.push((r, m)),
            _ => {}
        }
    }
}

pub fn snapshot(gd: &Path) -> Snapshot {
    let mut files = BTreeMap::new();
    let (mut size, mut newest) = (0u64, 0i64);
    for sub in ["mods", "versions", "config"] {
        let mut v = Vec::new();
        walk(&gd.join(sub), sub, &mut v);
        for (k, m) in v {
            let mt = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
            newest = newest.max(mt);
            if sub == "mods" {
                size += m.len();
            }
            files.insert(k, (m.len(), mt));
        }
    }
    let sig = signature(&files);
    let mods = files.keys().filter(|k| k.starts_with("mods/")).count();
    Snapshot { sig, files, mods, size, newest }
}

/// sha1("chemin:taille:mtime|…") trié par chemin
pub fn signature(files: &BTreeMap<String, (u64, i64)>) -> String {
    let s: Vec<String> = files.iter().map(|(k, (sz, mt))| format!("{k}:{sz}:{mt}")).collect();
    crate::net::sha1_hex(s.join("|").as_bytes())
}

/// (ajoutés, supprimés, modifiés) entre deux états, restreint aux mods
pub fn diff(old: &BTreeMap<String, (u64, i64)>, new: &BTreeMap<String, (u64, i64)>) -> (Vec<String>, Vec<String>, Vec<String>) {
    let m = |k: &String| k.starts_with("mods/");
    let add = new.keys().filter(|k| m(k) && !old.contains_key(*k)).cloned().collect();
    let rem = old.keys().filter(|k| m(k) && !new.contains_key(*k)).cloned().collect();
    let modi = new.iter().filter(|(k, v)| m(k) && old.get(*k).is_some_and(|o| o != *v)).map(|(k, _)| k.clone()).collect();
    (add, rem, modi)
}

/// Liste enregistrée dans config.json (clé `paladium.files`, format Python {chemin: [taille, mtime]})
fn files_from_cfg(v: &Value) -> BTreeMap<String, (u64, i64)> {
    v.as_object().into_iter().flatten()
        .filter_map(|(k, x)| Some((k.clone(), (x.get(0)?.as_u64()?, x.get(1)?.as_i64()?))))
        .collect()
}

fn custom_list(c: &crate::config::Config) -> Vec<Value> {
    c.extra.get("modded_servers").and_then(Value::as_array).cloned().unwrap_or_default()
}

/// État de Paladium + serveurs ajoutés à la main. Compare aussi les fichiers du jeu à la dernière photo :
/// `update` = {add, rem, mod} quand Paladium s'est mis à jour depuis (rien à la toute première photo).
#[tauri::command]
pub(crate) async fn pal_info(state: State<'_, AppState>) -> Res<Value> {
    let found = find();
    let (exe, dir) = found.clone().unwrap_or((None, None));
    let mut out = json!({
        "windows": cfg!(windows), "installed": exe.is_some(), "exe": exe, "dir": dir, "installing": INSTALLING.load(Ordering::Relaxed),
        "mods": 0, "size": 0, "newest": 0, "update": null,
    });
    if let Some(d) = dir {
        let snap = tokio::task::spawn_blocking(move || snapshot(&d)).await.map_err(err)?;
        out["mods"] = json!(snap.mods);
        out["size"] = json!(snap.size);
        out["newest"] = json!(snap.newest);
        let rec = state.cfg().extra.get("paladium").cloned().unwrap_or(Value::Null);
        if rec["sig"].as_str() != Some(snap.sig.as_str()) {
            let old = files_from_cfg(&rec["files"]);
            let first = old.is_empty();
            let (a, r, m) = diff(&old, &snap.files);
            let files: Map<String, Value> = snap.files.iter().map(|(k, (s, t))| (k.clone(), json!([s, t]))).collect();
            let rec = json!({"sig": snap.sig, "files": files, "time": chrono::Utc::now().timestamp()});
            state.edit(|c| { c.extra.insert("paladium".into(), rec); })?;
            if !first && (a.len() + r.len() + m.len()) > 0 {
                out["update"] = json!({"add": a.len(), "rem": r.len(), "mod": m.len()});
            }
        }
    }
    out["custom"] = json!(custom_list(&state.cfg()).into_iter().map(|mut e| {
        let ok = e["exe"].as_str().is_some_and(|p| Path::new(p).is_file());
        e["ok"] = json!(ok);
        e
    }).collect::<Vec<_>>());
    Ok(out)
}

fn spawn_detached(exe: &Path) -> Result<()> {
    let mut c = std::process::Command::new(exe);
    if let Some(p) = exe.parent() {
        c.current_dir(p);
    }
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    c.spawn().map_err(|e| anyhow!("Launcher introuvable ({}) : {e}", exe.display()))?;
    Ok(())
}

/// Ouvre le launcher officiel Paladium (exe vide) ou celui d'un serveur ajouté à la main. Il s'ouvre dans sa propre fenêtre et
/// installe lui-même les mises à jour avant de lancer le jeu.
#[tauri::command]
pub(crate) fn pal_open(state: State<AppState>, exe: String) -> Res<()> {
    let path = if exe.is_empty() {
        find().and_then(|f| f.0).ok_or("Launcher Paladium introuvable.")?
    } else {
        // seuls les launchers enregistrés par l'utilisateur peuvent être ouverts
        if !custom_list(&state.cfg()).iter().any(|e| e["exe"] == exe.as_str()) {
            return Err("Ce launcher n'est pas dans ta liste.".into());
        }
        PathBuf::from(exe)
    };
    spawn_detached(&path).map_err(err)
}

#[tauri::command]
pub(crate) fn pal_open_dir() -> Res<()> {
    let d = find().and_then(|f| f.1).ok_or("Dossier de Paladium introuvable.")?;
    open::that_detached(d).map_err(err)
}

/// Sélecteur de fichier .exe (fenêtre « Ajouter un serveur »)
#[tauri::command]
pub(crate) async fn pal_pick_exe(app: AppHandle) -> Option<String> {
    crate::pick_files(&app, "Programmes", &["exe"]).await.into_iter().next().map(|p| p.display().to_string())
}

#[tauri::command]
pub(crate) fn pal_add(state: State<AppState>, name: String, exe: String) -> Res<()> {
    let (name, exe) = (name.trim().to_owned(), exe.trim().trim_matches('"').to_owned());
    if name.is_empty() || !exe.to_lowercase().ends_with(".exe") || !Path::new(&exe).is_file() {
        return Err("Nom ou launcher (.exe) invalide.".into());
    }
    state.edit(|c| {
        let mut l = custom_list(c);
        if !l.iter().any(|e| e["exe"] == exe.as_str() && e["name"] == name.as_str()) {
            l.push(json!({"name": name, "exe": exe}));
        }
        c.extra.insert("modded_servers".into(), json!(l));
    })
}

#[tauri::command]
pub(crate) fn pal_remove(state: State<AppState>, name: String, exe: String) -> Res<()> {
    state.edit(|c| {
        let mut l = custom_list(c);
        l.retain(|e| !(e["exe"] == exe.as_str() && e["name"] == name.as_str()));
        c.extra.insert("modded_servers".into(), json!(l));
    })
}

fn prog(app: &AppHandle, pct: u32, msg: &str) {
    let _ = app.emit("pal-progress", json!({"pct": pct, "msg": msg}));
}

async fn install_work(app: &AppHandle) -> Result<()> {
    if !cfg!(windows) {
        bail!("Paladium n'existe que sous Windows.");
    }
    let dest = std::env::temp_dir().join("PaladiumGamesSetup.exe");
    let msg = "Téléchargement du launcher Paladium...";
    prog(app, 0, msg);
    let r = client().get(SETUP_URL).send().await?.error_for_status()?;
    let total = r.content_length().unwrap_or(0);
    let mut f = std::fs::File::create(&dest)?;
    let (mut got, mut last) = (0u64, 0u32);
    let mut st = r.bytes_stream();
    while let Some(ch) = st.next().await {
        let ch = ch?;
        f.write_all(&ch)?;
        got += ch.len() as u64;
        if total > 0 {
            let p = (got * 100 / total) as u32;
            if p != last {
                last = p;
                prog(app, p, msg);
            }
        }
    }
    drop(f);
    let head = std::fs::read(&dest).map(|b| b.len() >= 10_000_000 && b.starts_with(b"MZ")).unwrap_or(false);
    if !head {
        let _ = std::fs::remove_file(&dest);
        bail!("fichier téléchargé invalide");
    }
    prog(app, 100, "Installation en cours (accepte la fenêtre Windows si elle apparaît)...");
    let mut c = std::process::Command::new(&dest);
    c.args(["/SILENT", "/NORESTART"]);
    if c.spawn().is_err() {
        // élévation requise : on passe par la fenêtre d'autorisation de Windows
        let ps = format!("Start-Process -FilePath '{}' -ArgumentList '/SILENT','/NORESTART' -Verb RunAs", dest.display().to_string().replace('\'', "''"));
        let mut p = std::process::Command::new("powershell");
        p.args(["-NoProfile", "-Command", &ps]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            p.creation_flags(0x0800_0000);
        }
        p.spawn()?;
    }
    for _ in 0..180 {
        tokio::time::sleep(Duration::from_secs(2)).await;
        if find().is_some_and(|f| f.0.is_some()) {
            tokio::time::sleep(Duration::from_secs(3)).await;
            return Ok(());
        }
    }
    bail!("installation non terminée")
}

/// Télécharge le launcher officiel (≈ 50 Mo) et l'installe. L'interface l'ouvre ensuite.
#[tauri::command]
pub(crate) async fn pal_install(app: AppHandle) -> Res<()> {
    if INSTALLING.swap(true, Ordering::SeqCst) {
        return Err("Installation déjà en cours.".into());
    }
    let r = install_work(&app).await;
    INSTALLING.store(false, Ordering::SeqCst);
    r.map_err(|e| format!("Installation de Paladium impossible : {}", e.to_string().chars().take(160).collect::<String>()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_matches_python() {
        // hashlib.sha1("|".join("%s:%d:%d" % ...) for sorted items).hexdigest()
        let mut f = BTreeMap::new();
        f.insert("mods/b.pala".to_string(), (20u64, 1700000001i64));
        f.insert("config/x.cfg".to_string(), (3, 1700000000));
        assert_eq!(signature(&f), crate::net::sha1_hex(b"config/x.cfg:3:1700000000|mods/b.pala:20:1700000001"));
    }

    #[test]
    fn diff_only_mods() {
        let mut a = BTreeMap::new();
        a.insert("mods/a".to_string(), (1u64, 1i64));
        a.insert("mods/b".to_string(), (1, 1));
        a.insert("config/c".to_string(), (1, 1));
        let mut b = a.clone();
        b.remove("mods/a");
        b.insert("mods/b".into(), (2, 1));
        b.insert("mods/n".into(), (1, 1));
        b.insert("config/c".into(), (9, 9));
        let (add, rem, m) = diff(&a, &b);
        assert_eq!((add, rem, m), (vec!["mods/n".to_string()], vec!["mods/a".to_string()], vec!["mods/b".to_string()]));
        let cfg = json!({"mods/a": [1, 1], "bad": "x"});
        assert_eq!(files_from_cfg(&cfg).len(), 1);
    }

    #[test]
    fn snapshot_of_folder() {
        let d = std::env::temp_dir().join(format!("solvarix-pal-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(d.join("mods/sub")).unwrap();
        std::fs::create_dir_all(d.join("saves")).unwrap();
        std::fs::write(d.join("mods/a.pala"), b"12345").unwrap();
        std::fs::write(d.join("mods/sub/b.pala"), b"1").unwrap();
        std::fs::write(d.join("saves/ignored.dat"), b"1").unwrap();
        let s = snapshot(&d);
        assert_eq!(s.mods, 2);
        assert_eq!(s.size, 6);
        assert!(s.files.contains_key("mods/sub/b.pala"));
        assert!(!s.files.keys().any(|k| k.contains("saves")));
        assert!(s.newest > 0);
        let _ = std::fs::remove_dir_all(d);
    }
}
