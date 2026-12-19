//! Outils (portage de solvarix_pro / solvarix_plus / solvarix_gallery) : mondes, captures d'écran, performances, éditeur d'options.txt,
//! export / import / duplication d'instance, galerie de gameplay de l'accueil et lancement direct (`--play "Nom"`).
use anyhow::{anyhow, Result};
use base64::Engine;
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::config::{self, Config, Instance};
use crate::{err, AppState, Res};

/// Réglages JVM « Performance » de solvarix_pro (G1GC)
pub const JVM_FLAGS: &str = "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=100 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC \
-XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20 -XX:G1HeapWastePercent=5 \
-XX:G1MixedGCCountTarget=4 -XX:InitiatingHeapOccupancyPercent=15 -XX:G1MixedGCLiveThresholdPercent=90 \
-XX:G1RSetUpdatingPauseTimePercent=5 -XX:SurvivorRatio=32 -XX:+PerfDisableSharedMem -XX:MaxTenuringThreshold=1";

/// Instance + son dossier de jeu
pub(crate) fn ctx(st: &AppState, name: &str) -> Res<(Config, Instance, PathBuf)> {
    let (c, i) = st.inst(name)?;
    let g = c.gamedir(&i);
    Ok((c, i, g))
}

/// Refuse les noms qui sortent du dossier (« .. », séparateurs)
fn plain(name: &str) -> Res<&str> {
    if name.is_empty() || name.contains(['/', '\\']) || name.contains("..") {
        return Err("nom de fichier invalide".into());
    }
    Ok(name)
}

fn mtime(p: &Path) -> i64 {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn dir_size(p: &Path) -> u64 {
    let mut t = 0;
    let mut stack = vec![p.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            match e.file_type() {
                Ok(ft) if ft.is_dir() => stack.push(e.path()),
                Ok(_) => t += e.metadata().map(|m| m.len()).unwrap_or(0),
                Err(_) => {}
            }
        }
    }
    t
}

/// « Monde », puis « Monde (2) », « Monde (3) »... comme `unique()` du Python
pub fn unique(p: &Path) -> PathBuf {
    if !p.exists() {
        return p.to_path_buf();
    }
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    (2..).map(|n| p.with_file_name(format!("{name} ({n})"))).find(|q| !q.exists()).unwrap()
}

fn copy_dir(src: &Path, dst: &Path, skip: &[&str]) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)?.flatten() {
        let n = e.file_name();
        if skip.iter().any(|s| n.to_string_lossy() == *s) {
            continue;
        }
        let (s, d) = (e.path(), dst.join(&n));
        if e.file_type()?.is_dir() { copy_dir(&s, &d, skip)? } else { std::fs::copy(&s, &d)?; }
    }
    Ok(())
}

/// Ajoute un dossier au zip sous `prefix/...` (fichiers illisibles, comme session.lock en jeu, ignorés)
fn zip_add_dir<W: Write + std::io::Seek>(z: &mut zip::ZipWriter<W>, dir: &Path, prefix: &str) -> Result<()> {
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
    z.add_directory(format!("{prefix}/"), opts)?;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d)?.flatten() {
            let p = e.path();
            let rel = format!("{prefix}/{}", p.strip_prefix(dir)?.to_string_lossy().replace('\\', "/"));
            if e.file_type()?.is_dir() {
                z.add_directory(format!("{rel}/"), opts)?;
                stack.push(p);
            } else if let Ok(data) = std::fs::read(&p) {
                z.start_file(rel, opts)?;
                z.write_all(&data)?;
            }
        }
    }
    Ok(())
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Res<T> {
    tokio::task::spawn_blocking(f).await.map_err(err)?.map_err(err)
}

async fn save_dialog_as(app: &AppHandle, file_name: &str, filter_name: &str, exts: &[&str]) -> Option<PathBuf> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut d = app.dialog().file().add_filter(filter_name, exts).set_file_name(file_name);
    if let Some(desk) = dirs::desktop_dir() {
        d = d.set_directory(desk);
    }
    d.save_file(move |f| { let _ = tx.send(f); });
    rx.await.ok().flatten().and_then(|f| f.into_path().ok())
}

async fn save_dialog(app: &AppHandle, file_name: &str) -> Option<PathBuf> {
    save_dialog_as(app, file_name, "ZIP", &["zip"]).await
}

/// Exporte le rapport (texte anonymisé) du Docteur Solvarix dans un fichier, pour le partager
/// (forum, Discord, un autre joueur) sans passer par un service tiers.
#[tauri::command]
pub async fn doctor_export(app: AppHandle, name: String, report: String) -> Res<Option<String>> {
    let fname = format!("rapport-{}.txt", config::safe_name(&name));
    let Some(dest) = save_dialog_as(&app, &fname, "Texte", &["txt"]).await else { return Ok(None) };
    blocking(move || { std::fs::write(&dest, &report)?; Ok(Some(file_name(&dest))) }).await
}

#[cfg(windows)]
fn hidden(c: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    c.creation_flags(0x0800_0000) // CREATE_NO_WINDOW
}

#[derive(Serialize)]
pub struct World {
    name: String,
    mtime: i64,
    icon: Option<String>,
}

fn saves_dir(st: &AppState, name: &str) -> Res<PathBuf> {
    Ok(ctx(st, name)?.2.join("saves"))
}

fn world_dir(st: &AppState, name: &str, world: &str) -> Res<PathBuf> {
    let w = saves_dir(st, name)?.join(plain(world)?);
    if !w.is_dir() {
        return Err(format!("Monde « {world} » introuvable"));
    }
    Ok(w)
}

fn list_worlds(saves: &Path) -> Vec<World> {
    let mut ws: Vec<World> = std::fs::read_dir(saves).into_iter().flatten().flatten().filter_map(|e| {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if !p.is_dir() || name.starts_with('.') || !p.join("level.dat").exists() {
            return None;
        }
        let icon = std::fs::read(p.join("icon.png")).ok().filter(|b| b.len() < 512 * 1024)
            .map(|b| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b)));
        Some(World { mtime: mtime(&p.join("level.dat")), name, icon })
    }).collect();
    ws.sort_by_key(|w| -w.mtime);
    ws
}

/// Nom de fichier des sauvegardes de monde, même format que la version Python
fn safe_world(name: &str) -> String {
    name.chars().map(|c| if c.is_alphanumeric() || c == '_' || "-. ".contains(c) { c } else { '_' }).collect()
}

pub fn backup_world(saves: &Path, world: &str) -> Result<PathBuf> {
    let dir = config::backups_dir();
    std::fs::create_dir_all(&dir)?;
    let dst = dir.join(format!("monde-{}-{}.zip", safe_world(world), chrono::Local::now().format("%Y%m%d-%H%M%S")));
    let mut z = zip::ZipWriter::new(std::fs::File::create(&dst)?);
    zip_add_dir(&mut z, &saves.join(world), world)?;
    z.finish()?;
    Ok(dst)
}

/// Sauvegardes d'un monde : monde-<nom>-AAAAMMJJ-HHMMSS.zip
fn is_backup_of(file: &str, world: &str) -> bool {
    let Some(rest) = file.strip_prefix(&format!("monde-{}-", safe_world(world))) else { return false };
    let b = rest.as_bytes();
    rest.len() == 19 && rest.ends_with(".zip") && b[8] == b'-' && b[..8].iter().chain(&b[9..15]).all(u8::is_ascii_digit)
}

/// Extrait un monde zippé dans saves (level.dat à la racine ou dans un sous-dossier). Refuse les chemins hors du dossier.
pub fn extract_world(zpath: &Path, saves: &Path, newname: Option<&str>) -> Result<PathBuf> {
    std::fs::create_dir_all(saves)?;
    let tmp = saves.join(format!(".solvarix_tmp_{}", &uuid::Uuid::new_v4().simple().to_string()[..6]));
    let res = (|| -> Result<PathBuf> {
        std::fs::create_dir(&tmp)?;
        let mut z = zip::ZipArchive::new(std::fs::File::open(zpath)?)?;
        for i in 0..z.len() {
            let mut f = z.by_index(i)?;
            let rel = f.enclosed_name().ok_or_else(|| anyhow!("Archive invalide."))?;
            let out = tmp.join(rel);
            if f.is_dir() {
                std::fs::create_dir_all(&out)?;
            } else {
                if let Some(p) = out.parent() { std::fs::create_dir_all(p)?; }
                std::io::copy(&mut f, &mut std::fs::File::create(&out)?)?;
            }
        }
        let root = if tmp.join("level.dat").exists() {
            tmp.clone()
        } else {
            std::fs::read_dir(&tmp)?.flatten().map(|e| e.path()).find(|d| d.is_dir() && d.join("level.dat").exists())
                .ok_or_else(|| anyhow!("Cette archive ne contient pas de monde Minecraft (level.dat)."))?
        };
        let name = match newname {
            Some(n) => n.to_owned(),
            None if root == tmp => zpath.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Monde".into()),
            None => root.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Monde".into()),
        };
        let dest = unique(&saves.join(config::safe_name(&name)));
        std::fs::rename(&root, &dest)?;
        Ok(dest)
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    res
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

#[tauri::command]
pub async fn worlds_list(state: State<'_, AppState>, name: String) -> Res<Vec<World>> {
    let s = saves_dir(&state, &name)?;
    blocking(move || Ok(list_worlds(&s))).await
}

/// Tailles des mondes (calcul séparé : peut prendre quelques secondes sur de gros mondes)
#[tauri::command]
pub async fn worlds_sizes(state: State<'_, AppState>, name: String) -> Res<BTreeMap<String, u64>> {
    let s = saves_dir(&state, &name)?;
    blocking(move || Ok(list_worlds(&s).into_iter().map(|w| { let n = dir_size(&s.join(&w.name)); (w.name, n) }).collect())).await
}

#[tauri::command]
pub fn world_open(state: State<AppState>, name: String, world: String) -> Res<()> {
    open::that_detached(world_dir(&state, &name, &world)?).map_err(err)
}

#[tauri::command]
pub async fn world_backup(state: State<'_, AppState>, name: String, world: String) -> Res<String> {
    let w = world_dir(&state, &name, &world)?;
    let saves = w.parent().unwrap().to_path_buf();
    blocking(move || backup_world(&saves, &world).map(|p| file_name(&p))).await
}

/// Les 12 sauvegardes les plus récentes d'un monde
#[tauri::command]
pub fn world_backups(world: String) -> Vec<Value> {
    let mut fs: Vec<(i64, PathBuf)> = std::fs::read_dir(config::backups_dir()).into_iter().flatten().flatten()
        .filter(|e| is_backup_of(&e.file_name().to_string_lossy(), &world))
        .map(|e| (mtime(&e.path()), e.path())).collect();
    fs.sort_by_key(|(t, _)| -t);
    fs.into_iter().take(12).map(|(t, p)| json!({"file": file_name(&p), "mtime": t, "size": std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0)})).collect()
}

/// Restaure une sauvegarde en copie : « Monde (restauré 07-11-2026 14h30) »
#[tauri::command]
pub async fn world_restore(state: State<'_, AppState>, name: String, world: String, file: String) -> Res<String> {
    let saves = saves_dir(&state, &name)?;
    let z = config::backups_dir().join(plain(&file)?);
    if !is_backup_of(&file, &world) || !z.is_file() {
        return Err("Sauvegarde introuvable".into());
    }
    let ts = chrono::DateTime::<chrono::Local>::from(std::fs::metadata(&z).and_then(|m| m.modified()).map_err(err)?);
    let nm = format!("{world} (restauré {})", ts.format("%d-%m-%Y %Hh%M"));
    blocking(move || extract_world(&z, &saves, Some(&nm)).map(|p| file_name(&p))).await
}

#[tauri::command]
pub async fn world_duplicate(state: State<'_, AppState>, name: String, world: String) -> Res<String> {
    let w = world_dir(&state, &name, &world)?;
    let dest = unique(&w.with_file_name(format!("{world} - copie")));
    blocking(move || { copy_dir(&w, &dest, &["session.lock"])?; Ok(file_name(&dest)) }).await
}

/// Supprime un monde : sauvegarde d'abord, puis envoi à la corbeille
#[tauri::command]
pub async fn world_delete(state: State<'_, AppState>, name: String, world: String) -> Res<String> {
    let w = world_dir(&state, &name, &world)?;
    let saves = w.parent().unwrap().to_path_buf();
    blocking(move || {
        let z = backup_world(&saves, &world)?;
        trash::delete(&w).map_err(|e| anyhow!("Corbeille indisponible ({e}). Sauvegarde : {}", file_name(&z)))?;
        Ok(file_name(&z))
    }).await
}

#[tauri::command]
pub async fn world_import(app: AppHandle, state: State<'_, AppState>, name: String) -> Res<Vec<String>> {
    let saves = saves_dir(&state, &name)?;
    let files = crate::pick_files(&app, "Zip", &["zip"]).await;
    blocking(move || files.iter().map(|f| extract_world(f, &saves, None).map(|p| file_name(&p))).collect()).await
}

fn shots_dir(st: &AppState, name: &str) -> Res<PathBuf> {
    Ok(ctx(st, name)?.2.join("screenshots"))
}

fn is_image(n: &str) -> bool {
    let n = n.to_lowercase();
    n.ends_with(".png") || n.ends_with(".jpg") || n.ends_with(".jpeg")
}

fn shot_groups(d: &Path) -> Result<BTreeMap<String, String>> {
    let path = d.join(".solvarix-groups.json");
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

/// Les 300 captures les plus récentes
#[tauri::command]
pub async fn shots_list(state: State<'_, AppState>, name: String) -> Res<Vec<Value>> {
    let d = shots_dir(&state, &name)?;
    blocking(move || {
        let groups = shot_groups(&d)?;
        let mut fs: Vec<(i64, u64, String)> = std::fs::read_dir(&d).into_iter().flatten().flatten()
            .filter(|e| e.path().is_file() && is_image(&e.file_name().to_string_lossy()))
            .map(|e| (mtime(&e.path()), e.metadata().map(|m| m.len()).unwrap_or(0), e.file_name().to_string_lossy().into_owned())).collect();
        fs.sort_by_key(|f| -f.0);
        Ok(fs.into_iter().take(300).map(|(t, s, f)| json!({"file": f, "mtime": t, "size": s, "group": groups.get(&f).cloned().unwrap_or_default()})).collect())
    }).await
}

#[tauri::command]
pub async fn shot_set_group(state: State<'_, AppState>, name: String, file: String, group: String) -> Res<()> {
    let d = shots_dir(&state, &name)?;
    let file = plain(&file)?.to_owned();
    if !is_image(&file) || !d.join(&file).is_file() {
        return Err("Capture introuvable.".into());
    }
    let group = group.trim().to_owned();
    if group.len() > 64 || group.chars().any(char::is_control) {
        return Err("Nom de monde invalide (64 caractères maximum).".into());
    }
    blocking(move || {
        let mut groups = shot_groups(&d)?;
        if group.is_empty() {
            groups.remove(&file);
        } else {
            groups.insert(file, group);
        }
        let path = d.join(".solvarix-groups.json");
        let tmp = d.join(".solvarix-groups.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&groups)?)?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }).await
}

/// Contenu brut d'une capture (ArrayBuffer côté interface : pas de base64)
#[tauri::command]
pub async fn shot_read(state: State<'_, AppState>, name: String, file: String) -> Res<tauri::ipc::Response> {
    let p = shots_dir(&state, &name)?.join(plain(&file)?);
    tokio::fs::read(p).await.map(tauri::ipc::Response::new).map_err(err)
}

/// Supprime des captures (corbeille)
#[tauri::command]
pub async fn shots_delete(state: State<'_, AppState>, name: String, files: Vec<String>) -> Res<usize> {
    let d = shots_dir(&state, &name)?;
    for f in &files {
        plain(f)?;
    }
    blocking(move || Ok(files.iter().filter(|f| trash::delete(d.join(f)).is_ok()).count())).await
}

#[tauri::command]
pub fn shot_reveal(state: State<AppState>, name: String, file: String) -> Res<()> {
    let p = shots_dir(&state, &name)?.join(plain(&file)?);
    if cfg!(windows) {
        std::process::Command::new("explorer").args([std::ffi::OsStr::new("/select,"), p.as_os_str()]).spawn().map_err(err)?;
        return Ok(());
    }
    open::that_detached(p.parent().unwrap_or(&p)).map_err(err)
}

pub fn count_mods(gd: &Path) -> usize {
    std::fs::read_dir(gd.join("mods")).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".jar")).count()
}

pub fn has_shaders(gd: &Path) -> bool {
    std::fs::read_dir(gd.join("shaderpacks")).into_iter().flatten().next().is_some()
}

/// RAM conseillée selon le nombre de mods, les shaders et la mémoire du PC (60 % au plus)
pub fn recommend_ram(mods: usize, shaders: bool, total_mb: u64) -> u32 {
    let mut base: u64 = match mods { 0 => 3072, 1..=50 => 4096, 51..=150 => 6144, _ => 8192 };
    if shaders {
        base += 1024;
    }
    let cap = (2048u64.max(total_mb * 6 / 10)) / 512 * 512;
    base.min(cap).max(2048) as u32
}

fn junk_files(gd: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for sub in ["logs", "crash-reports"] {
        out.extend(std::fs::read_dir(gd.join(sub)).into_iter().flatten().flatten().map(|e| e.path())
            .filter(|p| p.is_file() && p.file_name().is_some_and(|n| n != "latest.log")));
    }
    out.extend(std::fs::read_dir(gd).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.is_file() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("hs_err_pid") && n.ends_with(".log"))));
    out
}

/// RAM idéale pour Minecraft à cet instant : la mémoire libre moins une marge pour Windows et les autres programmes
/// (10 % du PC, au moins 1,5 Go), sans dépasser 80 % du PC ni 16 Go. Retourne (RAM à donner en Mo, RAM libre en Mo).
pub fn adaptive_ram() -> (u32, u64) {
    let (total, avail, _, _) = sys_info();
    let ceil = (total * 80 / 100).min(16384).max(1024);
    let margin = 1536u64.max(total / 10);
    let ideal = avail.saturating_sub(margin).clamp(1536.min(ceil), ceil);
    (ideal as u32, avail)
}

pub fn sys_info() -> (u64, u64, usize, u64) {
    let mut s = sysinfo::System::new();
    s.refresh_memory();
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0);
    let root = config::root();
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let free = disks.list().iter().filter(|d| root.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len()).map(|d| d.available_space()).unwrap_or(0);
    (s.total_memory() / 1_048_576, s.available_memory() / 1_048_576, cores, free)
}

#[tauri::command]
pub async fn perf_analyze(state: State<'_, AppState>, name: Option<String>) -> Res<Value> {
    let cur = name.and_then(|n| ctx(&state, &n).ok());
    blocking(move || {
        let (ram, avail, cores, free) = sys_info();
        let inst = cur.map(|(_, i, gd)| {
            let (mods, sh) = (count_mods(&gd), has_shaders(&gd));
            let rec = recommend_ram(mods, sh, if ram > 0 { ram } else { 8192 });
            let junk: u64 = junk_files(&gd).iter().filter_map(|f| std::fs::metadata(f).ok()).map(|m| m.len()).sum();
            json!({"ram": i.ram, "mods": mods, "shaders": sh, "rec": rec, "junk": junk,
                   "ok_ram": i.ram + 256 >= rec && i.ram <= rec * 2, "ok_jvm": i.jvm.contains("UseG1GC")})
        });
        Ok(json!({"ram": ram, "avail": avail, "cores": cores, "free": free, "inst": inst}))
    }).await
}

/// Applique la RAM conseillée et, si demandé (ou si aucun argument n'est défini), les réglages JVM G1GC
#[tauri::command]
pub async fn perf_apply(state: State<'_, AppState>, name: String, replace_jvm: bool) -> Res<u32> {
    let (_, _, gd) = ctx(&state, &name)?;
    let rec = blocking(move || {
        let total = config::total_ram_mb();
        Ok(recommend_ram(count_mods(&gd), has_shaders(&gd), total))
    }).await?;
    state.edit(|c| {
        if let Some(i) = c.find_mut(&name) {
            if !i.jvm.contains("UseG1GC") && (i.jvm.trim().is_empty() || replace_jvm) {
                i.jvm = JVM_FLAGS.into();
            }
            i.ram = rec;
        }
    })?;
    Ok(rec)
}

/// Supprime les anciens journaux et rapports de crash. Retourne l'espace libéré (octets).
#[tauri::command]
pub async fn perf_clean(state: State<'_, AppState>, name: String) -> Res<u64> {
    let (_, _, gd) = ctx(&state, &name)?;
    blocking(move || Ok(junk_files(&gd).iter().filter_map(|f| {
        let n = std::fs::metadata(f).ok()?.len();
        std::fs::remove_file(f).ok().map(|_| n)
    }).sum())).await
}

/// Raccourci Bureau « Solvarix - <instance>.lnk » qui lance directement l'instance (--play)
#[tauri::command]
pub async fn make_shortcut(name: String) -> Res<String> {
    let fname: String = name.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c)).collect::<String>().trim().to_owned();
    let fname = if fname.is_empty() { "Instance".to_owned() } else { fname };
    shortcut(&name, fname).await
}

#[cfg(windows)]
async fn shortcut(name: &str, fname: String) -> Res<String> {
    let exe = std::env::current_exe().map_err(err)?;
    let q = |s: &str| s.replace('\'', "''");
    let dir = exe.parent().map(|p| p.display().to_string()).unwrap_or_default();
    let ps = format!(
        "$d=[Environment]::GetFolderPath('Desktop');$s=(New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $d 'Solvarix - {}.lnk'));\
         $s.TargetPath='{}';$s.Arguments='{}';$s.WorkingDirectory='{}';$s.IconLocation='{},0';$s.Save()",
        q(&fname), q(&exe.display().to_string()), q(&format!("--play \"{name}\"")), q(&dir), q(&exe.display().to_string()));
    let out = tokio::task::spawn_blocking(move || hidden(std::process::Command::new("powershell").args(["-NoProfile", "-Command", &ps])).output())
        .await.map_err(err)?.map_err(err)?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().chars().take(120).collect());
    }
    Ok(fname)
}

#[cfg(not(windows))]
async fn shortcut(_name: &str, _fname: String) -> Res<String> {
    Err("Les raccourcis Bureau ne sont disponibles que sous Windows.".into())
}

/// Instance demandée par `Solvarix.exe --play "Nom"` (renvoyée une seule fois)
pub fn play_arg(args: &[String]) -> Option<String> {
    let k = args.iter().position(|a| a == "--play")?;
    args.get(k + 1).filter(|n| !n.trim().is_empty()).cloned()
}

#[tauri::command]
pub fn take_play_arg() -> Option<String> {
    static TAKEN: AtomicBool = AtomicBool::new(false);
    if TAKEN.swap(true, Ordering::SeqCst) {
        return None;
    }
    play_arg(&std::env::args().collect::<Vec<_>>())
}

/// clé:valeur par ligne (la valeur peut contenir « : »)
pub fn parse_opts(text: &str) -> BTreeMap<String, String> {
    text.lines().filter_map(|l| l.split_once(':')).map(|(k, v)| (k.to_owned(), v.to_owned())).collect()
}

/// Remplace les clés existantes à leur place et ajoute les autres à la fin (ordre et lignes inconnues conservés)
pub fn merge_opts(text: &str, upd: &[(String, String)]) -> String {
    let mut seen = std::collections::HashSet::new();
    let mut lines: Vec<String> = text.lines().map(|l| {
        let k = l.split(':').next().unwrap_or("");
        match upd.iter().find(|(u, _)| u == k) {
            Some((u, v)) => { seen.insert(u.clone()); format!("{u}:{v}") }
            None => l.to_owned(),
        }
    }).collect();
    lines.extend(upd.iter().filter(|(k, _)| !seen.contains(k)).map(|(k, v)| format!("{k}:{v}")));
    lines.join("\n") + "\n"
}

pub fn write_opts(p: &Path, upd: &[(String, String)]) -> Result<()> {
    let old = std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(p, merge_opts(&old, upd))?;
    Ok(())
}

fn opts_pairs(upd: &Map<String, Value>) -> Vec<(String, String)> {
    upd.iter().filter(|(k, _)| !k.is_empty() && !k.contains([':', '\n', '\r']))
        .map(|(k, v)| (k.clone(), match v { Value::String(s) => s.replace(['\n', '\r'], ""), o => o.to_string() })).collect()
}

#[tauri::command]
pub async fn opts_read(state: State<'_, AppState>, name: String) -> Res<Value> {
    let p = ctx(&state, &name)?.2.join("options.txt");
    let txt = tokio::fs::read(&p).await.ok().map(|b| String::from_utf8_lossy(&b).into_owned());
    Ok(json!({"exists": txt.is_some(), "opts": parse_opts(txt.as_deref().unwrap_or(""))}))
}

#[tauri::command]
pub async fn opts_write(state: State<'_, AppState>, name: String, upd: Map<String, Value>) -> Res<()> {
    let p = ctx(&state, &name)?.2.join("options.txt");
    let pairs = opts_pairs(&upd);
    blocking(move || write_opts(&p, &pairs)).await
}

#[tauri::command]
pub fn opts_open(state: State<AppState>, name: String) -> Res<()> {
    let p = ctx(&state, &name)?.2.join("options.txt");
    if !p.exists() {
        return Err("Lance le jeu une fois pour créer options.txt.".into());
    }
    open::that_detached(p).map_err(err)
}

const SHARE_FOLDERS: &[&str] = &["mods", "config", "resourcepacks", "shaderpacks", "saves"];
const SHARE_FILES: &[&str] = &["options.txt", "servers.dat"];
const META: &str = "solvarix_instance.json";

fn share_folders(folders: &[String]) -> Vec<String> {
    folders.iter().filter(|f| SHARE_FOLDERS.contains(&f.as_str())).cloned().collect()
}

pub fn export_pack(i: &Instance, gd: &Path, mods_dir: &Path, dest: &Path, folders: &[String]) -> Result<()> {
    let tmp = dest.with_extension("zip.part");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&tmp)?);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
    let meta = json!({"name": i.name, "mc_version": i.mc_version, "loader": i.loader, "ram": i.ram, "jvm": i.jvm});
    z.start_file(META, opts)?;
    z.write_all(serde_json::to_string_pretty(&meta)?.as_bytes())?;
    for f in SHARE_FILES {
        if let Ok(data) = std::fs::read(gd.join(f)) {
            z.start_file(format!("game/{f}"), opts)?;
            z.write_all(&data)?;
        }
    }
    for fo in folders {
        let source = if fo == "mods" { mods_dir } else { gd }.join(fo);
        if source.is_dir() {
            zip_add_dir(&mut z, &source, &format!("game/{fo}"))?;
        }
    }
    z.finish()?;
    std::fs::rename(&tmp, dest)?;
    Ok(())
}

/// Importe un .zip exporté par Solvarix (Python ou Rust) dans instances/<nom>
pub fn import_pack(zpath: &Path, names: &[String], inst_root: &Path) -> Result<Instance> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(zpath)?)?;
    let meta: Value = {
        let mut f = z.by_name(META).map_err(|_| anyhow!("{META} absent : ce n'est pas une instance Solvarix"))?;
        let mut s = String::new();
        std::io::Read::read_to_string(&mut f, &mut s)?;
        serde_json::from_str(s.trim_start_matches('\u{feff}'))?
    };
    let base = config::safe_name(meta["name"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or("Import"));
    let mut name = base.clone();
    let mut n = 2;
    while names.contains(&name) || inst_root.join(&name).exists() {
        name = format!("{base} {n}");
        n += 1;
    }
    let out = inst_root.join(&name);
    std::fs::create_dir_all(&out)?;
    for k in 0..z.len() {
        let mut f = z.by_index(k)?;
        let Some(rel) = f.enclosed_name() else { continue };
        let Ok(rel) = rel.strip_prefix("game") else { continue };
        if f.is_dir() || rel.as_os_str().is_empty() {
            continue;
        }
        let t = out.join(rel);
        if let Some(p) = t.parent() { std::fs::create_dir_all(p)?; }
        std::io::copy(&mut f, &mut std::fs::File::create(&t)?)?;
    }
    Ok(Instance {
        name,
        mc_version: meta["mc_version"].as_str().unwrap_or("").into(),
        loader: meta["loader"].as_str().filter(|s| !s.is_empty()).unwrap_or("vanilla").into(),
        ram: meta["ram"].as_u64().or_else(|| meta["ram"].as_str().and_then(|s| s.parse().ok())).unwrap_or(4096).clamp(512, 65536) as u32,
        jvm: meta["jvm"].as_str().unwrap_or("").into(),
        gamedir: out.display().to_string(),
        ..Default::default()
    })
}

/// Exporte l'instance en .zip (fenêtre « Enregistrer sous »). None = annulé.
#[tauri::command]
pub async fn inst_export(app: AppHandle, state: State<'_, AppState>, name: String, folders: Vec<String>) -> Res<Option<String>> {
    let (c, i, gd) = ctx(&state, &name)?;
    crate::content::prepare_instance_mods(&c, &i).map_err(err)?;
    let mods_dir = crate::content::instance_content_dir(&c, &i);
    let Some(dest) = save_dialog(&app, &format!("{}.zip", config::safe_name(&i.name))).await else { return Ok(None) };
    let fo = share_folders(&folders);
    blocking(move || { export_pack(&i, &gd, &mods_dir, &dest, &fo)?; Ok(Some(file_name(&dest))) }).await
}

/// Importe une instance (.zip) et l'ajoute à la liste. None = annulé.
#[tauri::command]
pub async fn inst_import(app: AppHandle, state: State<'_, AppState>) -> Res<Option<String>> {
    let Some(zp) = crate::pick_files(&app, "ZIP", &["zip"]).await.into_iter().next() else { return Ok(None) };
    let names: Vec<String> = state.cfg().instances.iter().map(|i| i.name.clone()).collect();
    let inst = blocking(move || import_pack(&zp, &names, &config::instances_dir()).map_err(|e| anyhow!("Fichier invalide : {e}"))).await?;
    let n = inst.name.clone();
    state.edit(|c| { c.instances.push(inst); c.last = n.clone(); })?;
    Ok(Some(n))
}

/// Copie l'instance (fichiers choisis) dans instances/<nouveau nom>
#[tauri::command]
pub async fn inst_duplicate(state: State<'_, AppState>, name: String, new_name: String, folders: Vec<String>) -> Res<String> {
    let (c, i, gd) = ctx(&state, &name)?;
    crate::content::prepare_instance_mods(&c, &i).map_err(err)?;
    let mods_dir = crate::content::instance_content_dir(&c, &i);
    let nn = config::safe_name(&new_name);
    if c.find(&nn).is_some() {
        return Err("Ce nom existe déjà.".into());
    }
    let out = config::instances_dir().join(&nn);
    let fo = share_folders(&folders);
    let out2 = out.clone();
    blocking(move || {
        std::fs::create_dir_all(&out2)?;
        for f in SHARE_FILES {
            if gd.join(f).is_file() { std::fs::copy(gd.join(f), out2.join(f))?; }
        }
        for k in &fo {
            let source = if k == "mods" { &mods_dir } else { &gd }.join(k);
            if source.is_dir() { copy_dir(&source, &out2.join(k), &["session.lock"])?; }
        }
        Ok(())
    }).await?;
    let mut n = i;
    n.name = nn.clone();
    n.gamedir = out.display().to_string();
    n.extra.insert("playtime".into(), json!(0));
    n.extra.remove("sessions");
    n.extra.remove("last");
    state.edit(|c| { c.instances.push(n); c.last = nn.clone(); })?;
    Ok(nn)
}

const GALLERY_PROJECTS: &[&str] = &["complementary-reimagined", "bsl-shaders", "photon-shader", "miniature-shader", "complementary-unbound",
    "euphoria-patches", "sildurs-vibrant-shaders", "seus-renewed", "terralith", "bareboneslol"];
const DAY: f64 = 86400.0;

fn gallery_dir() -> PathBuf {
    config::root().join("gallery")
}

fn gallery_files() -> Vec<String> {
    std::fs::read_dir(gallery_dir()).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| is_image(n)).collect()
}

/// Télécharge jusqu'à 16 images (3 par projet) au plus une fois par jour, comme solvarix_gallery.fetch
#[tauri::command]
pub async fn gallery_fetch() -> Res<usize> {
    let d = gallery_dir();
    std::fs::create_dir_all(&d).map_err(err)?;
    let stamp = d.join("stamp.txt");
    let now = chrono::Utc::now().timestamp() as f64;
    let last: f64 = std::fs::read_to_string(&stamp).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0.0);
    if now - last < DAY && gallery_files().len() >= 6 {
        return Ok(0);
    }
    let mut got = 0;
    for p in GALLERY_PROJECTS {
        if got >= 16 {
            break;
        }
        let Ok(proj) = crate::net::get_json::<Value>(&format!("https://api.modrinth.com/v2/project/{p}")).await else { continue };
        let mut g: Vec<Value> = proj["gallery"].as_array().cloned().unwrap_or_default();
        g.sort_by_key(|x| (!x["featured"].as_bool().unwrap_or(false), x["ordering"].as_i64().unwrap_or(99)));
        for it in g.iter().take(3) {
            let Some(u) = it["raw_url"].as_str().or(it["url"].as_str()) else { continue };
            let fname = u.rsplit('/').next().unwrap_or("").to_owned();
            if plain(&fname).is_err() || !is_image(&fname) || d.join(&fname).exists() {
                continue;
            }
            if let Ok(b) = crate::net::get_bytes(u).await {
                if std::fs::write(d.join(&fname), b).is_ok() {
                    got += 1;
                }
            }
        }
    }
    let _ = std::fs::write(&stamp, now.to_string());
    Ok(got)
}

#[tauri::command]
pub fn gallery_list() -> Vec<String> {
    gallery_files()
}

#[tauri::command]
pub async fn gallery_read(file: String) -> Res<tauri::ipc::Response> {
    let p = gallery_dir().join(plain(&file)?);
    tokio::fs::read(p).await.map(tauri::ipc::Response::new).map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_parse_and_merge() {
        let txt = "version:3465\r\nrenderDistance:12\nkey_key.attack:key.mouse.left\nlang:fr_fr\nbroken line\n";
        let o = parse_opts(txt);
        assert_eq!(o["renderDistance"], "12");
        assert_eq!(o["key_key.attack"], "key.mouse.left");
        assert_eq!(o.len(), 4);
        let upd = vec![("renderDistance".to_owned(), "8".to_owned()), ("gamma".to_owned(), "0.50".to_owned())];
        let out = merge_opts(txt, &upd);
        assert_eq!(out, "version:3465\nrenderDistance:8\nkey_key.attack:key.mouse.left\nlang:fr_fr\nbroken line\ngamma:0.50\n");
        assert_eq!(merge_opts("", &upd), "renderDistance:8\ngamma:0.50\n");
        // une valeur contenant « : » reste entière
        assert_eq!(parse_opts("lastServer:mc.ex.net:25565")["lastServer"], "mc.ex.net:25565");
    }

    #[test]
    fn options_write_file() {
        let d = std::env::temp_dir().join(format!("solvarix_opts_{}", uuid::Uuid::new_v4().simple()));
        let p = d.join("options.txt");
        write_opts(&p, &[("maxFps".into(), "120".into())]).unwrap();
        write_opts(&p, &[("maxFps".into(), "260".into()), ("fullscreen".into(), "true".into())]).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "maxFps:260\nfullscreen:true\n");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ram_recommendation() {
        assert_eq!(recommend_ram(0, false, 16384), 3072);
        assert_eq!(recommend_ram(30, true, 16384), 5120);
        assert_eq!(recommend_ram(200, true, 32768), 9216);
        assert_eq!(recommend_ram(200, false, 8192), 4608); // plafond 60 % de 8 Go
        assert_eq!(recommend_ram(10, false, 2048), 2048);
    }

    #[test]
    fn world_backup_names() {
        assert!(is_backup_of("monde-Mon monde-20261107-143000.zip", "Mon monde"));
        assert!(is_backup_of("monde-a_b-20261107-143000.zip", "a/b"));
        assert!(!is_backup_of("monde-Mon monde-2-20261107-143000.zip", "Mon monde"));
        assert!(!is_backup_of("monde-Mon monde-20261107.zip", "Mon monde"));
    }

    #[test]
    fn play_argument() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(play_arg(&a(&["solvarix.exe", "--play", "Ma survie"])).as_deref(), Some("Ma survie"));
        assert_eq!(play_arg(&a(&["solvarix.exe", "--play"])), None);
        assert_eq!(play_arg(&a(&["solvarix.exe"])), None);
    }

    #[test]
    fn world_zip_roundtrip_and_share() {
        let d = std::env::temp_dir().join(format!("solvarix_w_{}", uuid::Uuid::new_v4().simple()));
        let saves = d.join("saves");
        std::fs::create_dir_all(saves.join("Monde/region")).unwrap();
        std::fs::write(saves.join("Monde/level.dat"), b"x").unwrap();
        std::fs::write(saves.join("Monde/region/r.0.0.mca"), b"y").unwrap();
        // zip au format Python (dossier du monde à la racine de l'archive)
        let z = d.join("w.zip");
        let mut zw = zip::ZipWriter::new(std::fs::File::create(&z).unwrap());
        zip_add_dir(&mut zw, &saves.join("Monde"), "Monde").unwrap();
        zw.finish().unwrap();
        let out = extract_world(&z, &saves, None).unwrap();
        assert_eq!(file_name(&out), "Monde (2)");
        assert!(out.join("region/r.0.0.mca").exists());
        assert_eq!(list_worlds(&saves).len(), 2);
        // export / import d'instance
        let inst = Instance { name: "Test".into(), mc_version: "1.21.1".into(), loader: "fabric".into(), ram: 6144, ..Default::default() };
        std::fs::write(d.join("options.txt"), "fov:0.5\n").unwrap();
        let pack = d.join("pack.zip");
        export_pack(&inst, &d, &d, &pack, &["saves".into()]).unwrap();
        let root = d.join("instances");
        let imp = import_pack(&pack, &["Test".into()], &root).unwrap();
        assert_eq!(imp.name, "Test 2");
        assert_eq!((imp.loader.as_str(), imp.ram), ("fabric", 6144));
        assert!(root.join("Test 2/options.txt").exists());
        assert!(root.join("Test 2/saves/Monde/level.dat").exists());
        let _ = std::fs::remove_dir_all(d);
    }
}
