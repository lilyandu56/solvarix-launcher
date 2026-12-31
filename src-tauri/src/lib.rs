//! Solvarix (Rust + Tauri) : commandes appelées par l'interface (ui/app.js).
mod accounts;
mod capes;
mod auth;
mod bedrock;
mod boost;
mod config;
mod compat;
mod content;
mod curseforge;
mod discord;
mod doctor;
mod forge;
mod gallery;
mod host;
mod install;
mod mcp;
mod stream;
mod tunnel;
mod launch;
mod modpacks;
mod music;
mod smtc;
mod mods;
mod nbt;
mod horizon;
mod net;
mod optifine;
mod paladium;
mod servers;
mod solvarix_loader;
mod sync;
mod sxcmd;
#[cfg(test)]
mod tests;
mod tools;
mod update;

use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::Notify;

use config::{Config, Instance};
use net::Reporter;

struct AppState {
    cfg: Mutex<Config>,
    playing: AtomicBool,
    kill: Notify,
    login_cancel: AtomicBool,
    discord: discord::Presence,
    /// Nom de l'instance en cours de jeu (affiché par la mini-fenêtre flottante)
    playing_name: Mutex<Option<String>>,
}

type Res<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl AppState {
    fn cfg(&self) -> Config {
        self.cfg.lock().unwrap().clone()
    }

    /// Modifie la config et l'enregistre aussitôt
    fn edit<R>(&self, f: impl FnOnce(&mut Config) -> R) -> Res<R> {
        let mut c = self.cfg.lock().unwrap();
        let r = f(&mut c);
        c.save().map_err(err)?;
        Ok(r)
    }

    fn inst(&self, name: &str) -> Res<(Config, Instance)> {
        let c = self.cfg();
        let i = c.find(name).cloned().ok_or_else(|| format!("Instance « {name} » introuvable"))?;
        Ok((c, i))
    }
}

#[tauri::command]
fn get_state(state: State<AppState>) -> Value {
    let (ram_total, ram_available, cpu_threads) = config::resource_snapshot();
    json!({
        "config": state.cfg().public(),
        "ram_total": ram_total,
        "ram_available": ram_available,
        "cpu_threads": cpu_threads,
        "version": config::VERSION,
        "mc_dir": config::mc_dir(),
        "root": config::root(),
        "playing": state.playing.load(Ordering::Relaxed),
    })
}

#[tauri::command]
fn resource_stats() -> Value {
    let (ram_total, ram_available, cpu_threads) = config::resource_snapshot();
    json!({ "ram_total": ram_total, "ram_available": ram_available, "cpu_threads": cpu_threads })
}

#[tauri::command]
fn set_option(state: State<AppState>, key: String, mut value: Value) -> Res<()> {
    if matches!(key.as_str(), "instances" | "account" | "last") {
        return Err("réglage protégé".into());
    }
    if key == "resource_sharing" {
        let settings: config::ResourceSharing = serde_json::from_value(value).map_err(err)?;
        settings.validate(config::total_ram_mb())?;
        value = serde_json::to_value(settings).map_err(err)?;
    }
    if key == "download_limit_kbps" {
        net::set_limit_kbps(value.as_u64().unwrap_or(0));
    }
    state.edit(|c| { c.extra.insert(key, value); })
}

#[tauri::command]
async fn update_check() -> Res<Value> {
    update::check().await.map_err(err)
}

/// Télécharge l'installateur de la nouvelle version, le lance, puis ferme le launcher.
#[tauri::command]
async fn update_install(app: AppHandle) -> Res<()> {
    let path = update::download(&app).await.map_err(err)?;
    update::launch(&path).map_err(err)?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn open_url(url: String) -> Res<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("adresse refusée".into());
    }
    open::that_detached(url).map_err(err)
}

#[tauri::command]
async fn versions() -> Res<Value> {
    let m: Value = net::get_json(install::MANIFEST).await.map_err(err)?;
    let list: Vec<Value> = m["versions"].as_array().into_iter().flatten()
        .map(|v| json!({"id": v["id"], "type": v["type"], "date": v["releaseTime"]})).collect();
    Ok(json!({"latest": m["latest"], "versions": list}))
}

#[tauri::command]
async fn loader_versions(loader: String) -> Option<Vec<String>> {
    install::supported_versions(&loader).await
}

/// Importe les profils du Minecraft Launcher officiel (`launcher_profiles.json`) comme instances. Retourne le nombre ajouté.
#[tauri::command]
fn mc_import(state: State<AppState>) -> Res<usize> {
    let file = config::mc_dir().join("launcher_profiles.json");
    let raw = std::fs::read_to_string(&file).map_err(|_| "Aucun Minecraft Launcher trouvé (launcher_profiles.json introuvable).".to_string())?;
    let data: Value = serde_json::from_str(&raw).map_err(err)?;
    let fabric = regex::Regex::new(r"fabric-loader-[\d.]+-(\d+\.\d+(?:\.\d+)?)$").unwrap();
    let neoforge = regex::Regex::new(r"^(\d+\.\d+(?:\.\d+)?)-neoforge").unwrap();
    let forge = regex::Regex::new(r"^(\d+\.\d+(?:\.\d+)?)-forge").unwrap();
    let vanilla = regex::Regex::new(r"^\d+\.\d+(?:\.\d+)?$").unwrap();
    let mut found: Vec<Instance> = Vec::new();
    for p in data["profiles"].as_object().into_iter().flat_map(|m| m.values()) {
        let vid = p["lastVersionId"].as_str().unwrap_or("");
        let (loader, mc) = if let Some(c) = fabric.captures(vid) { ("fabric", c[1].to_string()) }
            else if let Some(c) = neoforge.captures(vid) { ("neoforge", c[1].to_string()) }
            else if let Some(c) = forge.captures(vid) { ("forge", c[1].to_string()) }
            else if vanilla.is_match(vid) { ("vanilla", vid.to_string()) }
            else { continue };   // version inconnue (snapshot, mod...) : ignorée, comme dans le launcher Python
        let name: String = p["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(vid).chars().take(60).collect();
        found.push(Instance { name, mc_version: mc, loader: loader.into(), ram: 4096, auto: true, gamedir: p["gameDir"].as_str().unwrap_or("").to_string(), ..Default::default() });
    }
    state.edit(|c| {
        let mut n = 0;
        for i in found {
            if c.find(&i.name).is_some() { continue; }
            c.instances.push(i); n += 1;
        }
        n
    })
}

#[tauri::command]
fn create_instance(app: AppHandle, state: State<AppState>, name: String, mc_version: String, loader: String, ram: u32, auto: bool) -> Res<String> {
    let n = state.edit(|c| -> Res<String> {
        let base = config::safe_name(&name);
        let mut n = base.clone();
        let mut k = 2;
        while c.find(&n).is_some() {
            n = format!("{base} ({k})");
            k += 1;
        }
        std::fs::create_dir_all(config::instances_dir().join(config::safe_name(&n)).join("mods")).map_err(err)?;
        c.instances.push(Instance { name: n.clone(), mc_version, loader, ram, auto, ..Default::default() });
        c.last = n.clone();
        Ok(n)
    })??;
    let name2 = n.clone();
    tauri::async_runtime::spawn(async move {
        let st = app.state::<AppState>();
        let Some(inst) = st.cfg().instances.iter().find(|i| i.name == name2).cloned() else { return };
        let gamedir = st.cfg().gamedir(&inst);
        let rep = Reporter::new(app.clone());
        if let Err(e) = content::install_default_mods(&inst, &gamedir, &rep).await {
            rep.log(&format!("Mods par défaut non installés : {e}"));
        }
    });
    Ok(n)
}

#[tauri::command]
fn update_instance(state: State<AppState>, name: String, patch: Value) -> Res<()> {
    state.edit(|c| {
        if let Some(i) = c.find_mut(&name) {
            if let Some(r) = patch["ram"].as_u64() { i.ram = r.clamp(512, 65536) as u32; }
            if let Some(s) = patch["jvm"].as_str() { i.jvm = s.trim().into(); }
            if let Some(s) = patch["server"].as_str() { i.server = s.trim().into(); }
            if let Some(b) = patch["auto"].as_bool() { i.auto = b; }
        if let Some(b) = patch["ram_auto"].as_bool() { i.ram_auto = b; }
        }
    })
}

#[tauri::command]
fn delete_instance(state: State<AppState>, name: String) -> Res<()> {
    state.edit(|c| {
        c.instances.retain(|i| i.name != name);
        if c.last == name {
            c.last = c.instances.first().map(|i| i.name.clone()).unwrap_or_default();
        }
    })
}

#[tauri::command]
fn select_instance(state: State<AppState>, name: String) -> Res<()> {
    state.edit(|c| c.last = name)
}

/// Panorama + logo du menu titre, lus dans le jar du jeu (comme la version Python)
#[tauri::command]
fn title_assets(version: Option<String>, skip: Option<Vec<String>>) -> Value {
    use base64::Engine;
    use std::io::Read;
    let mc = config::mc_dir();
    let mut cands: Vec<String> = version.into_iter().filter(|v| !v.is_empty()).collect();
    if let Ok(rd) = std::fs::read_dir(mc.join("versions")) {
        let mut others: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        others.sort();
        others.reverse();
        for o in others { if !cands.contains(&o) { cands.push(o); } }
    }
    let b64 = |b: &[u8]| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b));
    let skip = skip.unwrap_or_default();
    for v in cands {
        if skip.contains(&v) { continue; }
        let jar = mc.join("versions").join(&v).join(format!("{v}.jar"));
        let Ok(f) = std::fs::File::open(&jar) else { continue };
        let Ok(mut z) = zip::ZipArchive::new(f) else { continue };
        let mut get = |name: &str| -> Option<Vec<u8>> {
            let mut e = z.by_name(name).ok()?;
            let mut buf = Vec::new();
            e.read_to_end(&mut buf).ok()?;
            Some(buf)
        };
        let faces: Vec<Option<Vec<u8>>> = (0..4).map(|i| get(&format!("assets/minecraft/textures/gui/title/background/panorama_{i}.png"))).collect();
        let logo = get("assets/minecraft/textures/gui/title/minecraft.png");
        let edition = get("assets/minecraft/textures/gui/title/edition.png");
        // le logo vient du jar de l'instance (comme game_tex en Python) ; le panorama peut manquer (26.x : faces de 1 px)
        if logo.is_none() { continue; }
        return json!({
            "version": v,
            "faces": if faces.iter().any(|f| f.is_none()) { Vec::new() } else { faces.iter().map(|f| b64(f.as_ref().unwrap())).collect::<Vec<_>>() },
            "logo": logo.as_deref().map(b64),
            "edition": edition.as_deref().map(b64),
        });
    }
    Value::Null
}

/// Images du bandeau d'accueil (dossier `gallery`, rempli par tools::gallery_fetch comme la version Python)
#[tauri::command]
async fn hero_shots(n: Option<usize>) -> Res<Vec<String>> {
    tokio::task::spawn_blocking(move || gallery::list(n.unwrap_or(8))).await.map_err(err)
}

#[tauri::command]
async fn hero_shot(name: String) -> Res<String> {
    tokio::task::spawn_blocking(move || gallery::image(&name)).await.map_err(err)?.map_err(err)
}

/// Versions déjà présentes dans .minecraft (installées par un autre launcher)
#[tauri::command]
fn official_versions() -> Vec<String> {
    let vd = config::mc_dir().join("versions");
    let mut v: Vec<String> = std::fs::read_dir(vd).into_iter().flatten().flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| install::version_json(&config::mc_dir(), n).exists())
        .collect();
    v.sort();
    v
}

#[tauri::command]
fn add_official(state: State<AppState>, id: String) -> Res<String> {
    let mc = config::mc_dir();
    let raw = std::fs::read_to_string(install::version_json(&mc, &id)).map_err(err)?;
    let j: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(err)?;
    let mcv = j["inheritsFrom"].as_str().unwrap_or(&id).to_owned();
    let low = id.to_lowercase();
    let mut loader = ["neoforge", "optifine", "fabric", "quilt", "forge"].into_iter().find(|l| low.contains(l)).unwrap_or("vanilla").to_owned();
    if loader == "fabric" && raw.to_lowercase().contains("legacyfabric") {
        loader = "legacyfabric".into();
    }
    let ram = (config::total_ram_mb().saturating_sub(2048)).clamp(2048, 4096) as u32;
    let name = format!(".minecraft {id}");
    state.edit(|c| {
        if c.find(&name).is_none() {
            c.instances.push(Instance { name: name.clone(), mc_version: mcv, loader, ram, installed_id: id, gamedir: mc.display().to_string(), ..Default::default() });
        }
        c.last = name.clone();
        name
    })
}

#[tauri::command]
fn open_folder(state: State<AppState>, name: String, sub: String) -> Res<()> {
    let (c, i) = state.inst(&name)?;
    let mut p = if sub == "mods" { content::instance_content_dir(&c, &i) } else { c.gamedir(&i) };
    if !sub.is_empty() && !sub.contains("..") {
        p = p.join(sub);
    }
    std::fs::create_dir_all(&p).map_err(err)?;
    open::that_detached(p).map_err(err)
}

#[tauri::command]
fn open_dir(which: String) -> Res<()> {
    let p = match which.as_str() {
        "backups" => config::backups_dir(),
        "skins" => config::skins_dir(),
        _ => config::root(),
    };
    std::fs::create_dir_all(&p).map_err(err)?;
    open::that_detached(p).map_err(err)
}

async fn play_flow(app: &AppHandle, st: &AppState, name: &str, world: Option<String>, rep: &Reporter) -> anyhow::Result<i32> {
    let (mut cfg, mut inst) = st.inst(name).map_err(anyhow::Error::msg)?;
    let gamedir = cfg.gamedir(&inst);
    if let Some(world) = &world {
        if world.is_empty() || world.contains(['/', '\\']) || world.contains("..")
            || !gamedir.join("saves").join(world).join("level.dat").is_file()
        {
            return Err(anyhow::anyhow!("Monde introuvable dans cette instance."));
        }
    }

    if inst.loader.eq_ignore_ascii_case("vanilla") {
        let launcher = horizon::launcher(rep).await?;
        let versions = tokio::process::Command::new(&launcher)
            .args(["versions", "--installed", "--json"]).output().await?;
        anyhow::ensure!(versions.status.success(), "Impossible de lire les versions Horizon : {}", String::from_utf8_lossy(&versions.stderr));
        let versions: Value = serde_json::from_slice(&versions.stdout)?;
        if versions["installed"].as_array().is_some_and(|list| list.is_empty()) {
            tokio::process::Command::new(&launcher).env("HORIZON_HOME", &gamedir).spawn()?;
            anyhow::bail!("Première utilisation : connectez votre compte Minecraft Java dans Horizon, installez et préparez une version, puis cliquez sur Jouer dans Solvarix.");
        }
        rep.status("Recherche des mises à jour Horizon...");
        let mut update = tokio::process::Command::new(&launcher);
        update.arg("update").env("HORIZON_HOME", &gamedir);
        #[cfg(windows)]
        update.creation_flags(0x08000000);
        match update.output().await {
            Ok(output) => {
                rep.log(&String::from_utf8_lossy(&output.stdout));
                if !output.status.success() {
                    rep.log("Mise à jour Horizon indisponible. Lancement de la version installée.");
                    rep.log(&String::from_utf8_lossy(&output.stderr));
                }
            }
            Err(error) => rep.log(&format!("Mise à jour Horizon indisponible : {error}")),
        }
        rep.status("Démarrage de Horizon...");
        let mut command = tokio::process::Command::new(&launcher);
        command.args(["play", "--instance", "horizon"])
            .env("HORIZON_HOME", &gamedir);
        #[cfg(windows)]
        command.creation_flags(0x08000000);
        if let Some(world) = &world {
            command.arg("--world").arg(world);
        }
        let mut child = command.spawn()?;
        let _ = app.emit("game-started", &inst.name);
        *st.playing_name.lock().unwrap() = Some(inst.name.clone());
        let result = child.wait().await;
        *st.playing_name.lock().unwrap() = None;
        let status = result?;
        anyhow::ensure!(status.success(), "Horizon a quitté avec le statut {status}");
        return Ok(0);
    }
    let mc = config::mc_dir();
    let mods_dir = content::prepare_instance_mods(&cfg, &inst).map_err(anyhow::Error::msg)?;

    // « toujours la dernière version » : suit la dernière release
    if inst.auto {
        if let Ok(m) = net::get_json::<Value>(install::MANIFEST).await {
            if let Some(latest) = m["latest"]["release"].as_str() {
                if latest != inst.mc_version {
                    rep.log(&format!("Nouvelle version de Minecraft : {latest}"));
                    inst.mc_version = latest.into();
                    inst.installed_id.clear();
                }
            }
        }
    }

    let (id, v) = install::ensure_installed(&mc, &inst.loader, &inst.mc_version, &inst.installed_id, rep).await?;
    if id != inst.installed_id || cfg.find(name).map(|i| &i.mc_version) != Some(&inst.mc_version) {
        let (mcv, iid) = (inst.mc_version.clone(), id.clone());
        st.edit(|c| if let Some(i) = c.find_mut(name) { i.mc_version = mcv; i.installed_id = iid; }).map_err(anyhow::Error::msg)?;
    }

    let java = match install::ensure_java(&mc, &v, rep).await {
        Ok(j) => j,
        Err(e) => {
            rep.log(&format!("Java de Mojang indisponible ({e}) : utilisation du Java du système"));
            PathBuf::from(if cfg!(windows) { "java.exe" } else { "java" })
        }
    };

    if cfg.opt_bool("auto_backup", true) {
        // En tâche de fond : zipper les mondes ne doit pas retarder le lancement du jeu.
        let (n, g, rep2) = (inst.name.clone(), gamedir.clone(), rep.clone());
        tokio::spawn(async move {
            match tokio::task::spawn_blocking(move || content::backup_worlds(&n, &g, 5)).await {
                Ok(Ok(Some(p))) => rep2.log(&format!("Mondes sauvegardés : {}", p.display())),
                Ok(Ok(None)) => {}
                Ok(Err(e)) => rep2.log(&format!("Sauvegarde des mondes impossible : {e}")),
                Err(e) => rep2.log(&format!("Sauvegarde des mondes impossible : {e}")),
            }
        });
    }

    rep.status("Connexion au compte...");
    let (user, uuid, token) = auth::session(&mut cfg.account).await?;
    let acct = cfg.account.clone();
    st.edit(|c| c.account = acct).map_err(anyhow::Error::msg)?;

    // Loader Solvarix : jar du loader (dernière release GitHub, ou copie en cache hors ligne) dans les mods
    if inst.loader == "solvarix" {
        if let Err(e) = solvarix_loader::deploy(&mods_dir, &inst.mc_version).await { rep.log(&format!("Loader Solvarix : {e}")); }
    }
    // SolvarixSync : mod compagnon (messages en jeu, état réel du jeu)
    let mut sync_srv: Option<sync::Server> = None;
    if inst.loader != "vanilla" && cfg.opt_bool("sync", true) {
        match sync::ensure(&inst.loader, &inst.mc_version, &mods_dir) {
            Ok(true) => {
                let r = rep.clone();
                let skin_app = app.clone();
                let skin_token = token.clone();
                let skin_ms = cfg.account.mode == "microsoft";
                let hello = vec![format!("skinsdir {}", config::skins_dir().display()), format!("capesdir {}", config::capes_dir().display()), perm_line()];
                let music_app = app.clone();
                match sync::Server::start_with(hello, move |l| {
                    if let Some(s) = sync::status_for(&l) {
                        r.status(&s);
                    }
                    r.log(&format!("[SolvarixSync] {l}"));
                    // Commandes /sx et /solvarix tapees dans le chat : le launcher repond dans le jeu
                    sxcmd::note_ready(&l);
                    if let Some(args) = l.strip_prefix("cmd ") { sync::send_current(&format!("msg {}", sxcmd::reply(args))); }
                    // Musique (Spotify / Deezer) : commandes du menu Echap du jeu
                    if l.starts_with("music ") { music::handle_line(&music_app, &l); }
                    if l.starts_with("ready") || l.starts_with("hello") { music::handle_line(&music_app, "music state"); }
                    if l.starts_with("ready") { music::auto_link(&music_app); }
                    // Quêtes de la boutique : le mod envoie « q <métrique> <n> » (marche, blocs cassés, minutes en monde, Nether / End)
                    if let Some(rest) = l.strip_prefix("q ") {
                        let mut it = rest.split_whitespace();
                        if let (Some(m), Some(n)) = (it.next(), it.next().and_then(|v| v.parse::<u32>().ok())) {
                            if matches!(m, "walk" | "mined" | "world_min" | "play_min" | "nether" | "end") && n > 0 && n < 100_000 {
                                let _ = music_app.emit("quest-metric", json!({"m": m, "n": n}));
                            }
                        }
                    }
                    // Cape choisie dans le menu du jeu : le launcher la reprend (liste Capes) et prévient l'interface
                    if let Some(sel) = l.strip_prefix("cape ") {
                        let sel = sel.trim().to_owned();
                        let st = music_app.state::<AppState>();
                        let _ = st.edit(|c| {
                            if sel.is_empty() || sel == "+" || sel == "-" {
                                let f = c.extra.get("custom_cape").and_then(|v| v.get("file")).cloned().unwrap_or(json!(""));
                                c.extra.insert("custom_cape".into(), json!({"file": f, "enabled": false}));
                            } else { capes::select(c, &sel); }
                        });
                        let _ = music_app.emit("cape-changed", json!({"sel": sel}));
                    }
                    // Skin changé depuis le menu du jeu : appliqué au compte Microsoft + launcher mis à jour
                    if let Some(rest) = l.strip_prefix("skin ") {
                        if let Some((variant, file)) = rest.split_once(' ') {
                            let (variant, file) = (variant.to_owned(), file.trim().to_owned());
                            let (app, token) = (skin_app.clone(), skin_token.clone());
                            tauri::async_runtime::spawn(async move {
                                let mut error: Option<String> = None;
                                let mut applied = false;
                                if skin_ms {
                                    match content::skin_apply(&token, &file, &variant).await {
                                        Ok(()) => applied = true,
                                        Err(e) => error = Some(e.to_string()),
                                    }
                                }
                                let _ = app.emit("skin-changed", json!({"file": file, "variant": variant, "applied": applied, "error": error}));
                            });
                        }
                    }
                }).await {
                    Ok(s) => sync_srv = Some(s),
                    Err(e) => rep.log(&format!("SolvarixSync : {e}")),
                }
            }
            Ok(false) => {}
            Err(e) => rep.log(&format!("SolvarixSync : {e}")),
        }
    }
    let jvm_extra = match &sync_srv {
        Some(s) => format!("{} -Dsolvarix.sync.port={}", inst.jvm, s.port),
        None => inst.jvm.clone(),
    };
    let game_ram = if inst.ram_auto {
        let (ideal, free) = tools::adaptive_ram();
        rep.log(&format!("RAM adaptée au PC : {ideal} Mo (libre : {free} Mo, réglage de l'instance : {} Mo)", inst.ram));
        ideal
    } else { inst.ram };
    let jvm_extra = match capes::prepare(&cfg, &uuid).await {
        Ok(a) if !a.is_empty() => format!("{jvm_extra} {a}"),
        Ok(_) => jvm_extra,
        Err(e) => { rep.log(&format!("Cape perso : {e}")); jvm_extra }
    };
    let cmd = launch::build_command(&launch::LaunchOpts {
        mc: &mc, id: &id, version: &v, java: &java, gamedir: &gamedir, username: &user, uuid: &uuid, token: &token,
        ram: game_ram, jvm_extra: &jvm_extra, server: &inst.server, world: world.as_deref(),
    })?;
    let mut crash_watch = mods::before_launch(app, &cfg, &inst, &gamedir, &mods_dir, rep).await;
    let stage = content::ModStage::prepare(&gamedir.join("mods"), &mods_dir).map_err(anyhow::Error::msg)?;
    let main_idx = cmd.iter().position(|a| Some(a.as_str()) == v["mainClass"].as_str()).unwrap_or(0);
    rep.log(&format!("$ {} ... {} ({} arguments)", cmd[0], cmd[main_idx], cmd.len()));
    rep.status("Minecraft est en cours d'exécution");
    let _ = app.emit("game-started", &inst.name);
    *st.playing_name.lock().unwrap() = Some(inst.name.clone());
    if cfg.opt_bool("discord_rpc", true) {
        let details = world.as_deref().map(|w| format!("Monde : {w}")).unwrap_or_else(|| format!("Minecraft {}", inst.mc_version));
        st.discord.set(&inst.name, &details, chrono::Utc::now().timestamp());
    }

    let keep_open = cfg.opt_bool("keep_open", false);
    let win = app.get_webview_window("main");
    if !keep_open {
        if let Some(w) = &win { let _ = w.minimize(); }
    }
    let mut code = doctor::track_session(app, &inst.name, launch::run(cmd.clone(), &gamedir, rep, &st.kill)).await;
    if let Some(stage) = stage { stage.restore().map_err(anyhow::Error::msg)?; }
    sync::remove(&mods_dir); sync::remove(&gamedir.join("mods"));
    if mods::retry_after_crash(&mut crash_watch, &code, &inst, &gamedir, &mods_dir, rep) {
        rep.status("Relance avec les mods incompatibles désactivés...");
        let _retry_watch = mods::before_launch(app, &cfg, &inst, &gamedir, &mods_dir, rep).await;
        let stage = content::ModStage::prepare(&gamedir.join("mods"), &mods_dir).map_err(anyhow::Error::msg)?;
        code = doctor::track_session(app, &inst.name, launch::run(cmd, &gamedir, rep, &st.kill)).await;
        if let Some(stage) = stage { stage.restore().map_err(anyhow::Error::msg)?; }
        sync::remove(&mods_dir); sync::remove(&gamedir.join("mods"));
    }
    if !keep_open {
        if let Some(w) = &win { let _ = w.unminimize(); let _ = w.set_focus(); }
    }
    if cfg.opt_bool("discord_rpc", true) { st.discord.idle(); } else { st.discord.clear(); }
    *st.playing_name.lock().unwrap() = None;
    code
}

#[tauri::command]
fn play(app: AppHandle, state: State<AppState>, name: String, world: Option<String>) -> Res<()> {
    if state.playing.swap(true, Ordering::SeqCst) {
        return Err("Minecraft est déjà en cours de lancement.".into());
    }
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        let st = app2.state::<AppState>();
        let rep = Reporter::new(app2.clone());
        let res = play_flow(&app2, &st, &name, world, &rep).await;
        st.playing.store(false, Ordering::SeqCst);
        match res {
            Ok(code) => { let _ = app2.emit("game-exit", code); }
            Err(e) => { let _ = app2.emit("game-error", format!("{e:#}")); }
        }
    });
    Ok(())
}

#[tauri::command]
fn kill_game(state: State<AppState>) {
    state.kill.notify_waiters();
}

/// Nom de l'instance en cours (pour qu'une mini-fenêtre tout juste ouverte reflète l'état actuel)
#[tauri::command]
fn miniplayer_state(state: State<AppState>) -> Option<String> {
    state.playing_name.lock().unwrap().clone()
}

/// Ouvre (ou ramène au premier plan) la petite fenêtre flottante "mini-launcher"
#[tauri::command]
fn open_miniplayer(app: AppHandle) -> Res<()> {
    if let Some(w) = app.get_webview_window("miniplayer") {
        return w.set_focus().map_err(err);
    }
    tauri::WebviewWindowBuilder::new(&app, "miniplayer", tauri::WebviewUrl::App("miniplayer.html".into()))
        .title("Solvarix")
        .inner_size(240.0, 110.0)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .decorations(false)
        .build()
        .map(|_| ())
        .map_err(err)
}

/// Ramène la fenêtre principale au premier plan (bouton « Launcher » de la mini-fenêtre)
#[tauri::command]
fn show_main_window(app: AppHandle) -> Res<()> {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        w.show().map_err(err)?;
        w.set_focus().map_err(err)?;
    }
    Ok(())
}

/// Installe sans lancer (bouton « Préinstaller »)
#[tauri::command]
async fn preinstall(app: AppHandle, state: State<'_, AppState>, name: String) -> Res<String> {
    let (_, inst) = state.inst(&name)?;
    let rep = Reporter::new(app);
    let mc = config::mc_dir();
    let (id, v) = install::ensure_installed(&mc, &inst.loader, &inst.mc_version, &inst.installed_id, &rep).await.map_err(err)?;
    install::ensure_java(&mc, &v, &rep).await.map_err(err)?;
    let iid = id.clone();
    state.edit(|c| if let Some(i) = c.find_mut(&name) { i.installed_id = iid; })?;
    Ok(id)
}

/// Force une re-vérification complète des fichiers (jar, bibliothèques, assets) au prochain lancement
/// (bouton « Réparer l'installation »), au cas où des fichiers auraient été corrompus ou supprimés.
async fn verify_files_impl(app: &AppHandle, state: &AppState, name: &str) -> Res<String> {
    let (_, inst) = state.inst(name)?;
    let rep = Reporter::new(app.clone());
    let mc = config::mc_dir();
    if !inst.installed_id.is_empty() {
        if let Ok(v) = install::resolve(&mc, &inst.installed_id) {
            install::forget_assets_verified(&mc, &v);
        }
    }
    let (id, _v) = install::ensure_installed(&mc, &inst.loader, &inst.mc_version, &inst.installed_id, &rep).await.map_err(err)?;
    let iid = id.clone();
    state.edit(|c| if let Some(i) = c.find_mut(name) { i.installed_id = iid; })?;
    Ok(id)
}

/// Force une re-vérification complète des fichiers (jar, bibliothèques, assets) au prochain lancement
/// (bouton « Réparer l'installation »), au cas où des fichiers auraient été corrompus ou supprimés.
#[tauri::command]
async fn verify_files(app: AppHandle, state: State<'_, AppState>, name: String) -> Res<String> {
    verify_files_impl(&app, &state, &name).await
}

/// Réparation globale : relance la vérification sur toutes les instances déjà installées.
/// Retourne le nombre d'instances vérifiées avec succès et la liste de celles en échec.
#[tauri::command]
async fn verify_all_files(app: AppHandle, state: State<'_, AppState>) -> Res<(usize, Vec<String>)> {
    let names: Vec<String> = state.cfg().instances.iter().filter(|i| !i.installed_id.is_empty()).map(|i| i.name.clone()).collect();
    let mut ok = 0;
    let mut failed = Vec::new();
    for name in names {
        match verify_files_impl(&app, &state, &name).await {
            Ok(_) => ok += 1,
            Err(_) => failed.push(name),
        }
    }
    Ok((ok, failed))
}

#[tauri::command]
async fn ms_login_start(state: State<'_, AppState>) -> Res<auth::DeviceCode> {
    state.login_cancel.store(false, Ordering::SeqCst);
    let cid = state.cfg().account.client_id;
    auth::device_start(&cid).await.map_err(err)
}

#[tauri::command]
async fn ms_login_poll(state: State<'_, AppState>, dc: auth::DeviceCode, add: Option<bool>) -> Res<Value> {
    let add = add.unwrap_or(false);
    let base = state.cfg().account;
    if add { accounts::can_add(&state.cfg()).map_err(err)?; }
    let mut acct = if add { config::Account { client_id: base.client_id.clone(), ..Default::default() } } else { base };
    let tok = auth::device_poll(&acct.client_id, &dc, &state.login_cancel).await.map_err(err)?;
    let profile = auth::finish_login(&mut acct, &tok).await.map_err(err)?;
    state.edit(|c| accounts::install_active(c, acct, add))??;
    let (cosmetics, cosmetics_message) = match content::import_microsoft_cosmetics(&profile.id, &profile.skins, &profile.capes).await {
        Ok(cosmetics) => (Some(cosmetics), None),
        Err(e) => (None, Some(format!("Connexion réussie, mais skins/capes non synchronisés : {e}"))),
    };
    Ok(json!({
        "config": state.cfg().public(),
        "cosmetics": cosmetics,
        "cosmetics_message": cosmetics_message,
    }))
}

#[tauri::command]
async fn mc_cosmetics_sync(state: State<'_, AppState>) -> Res<Value> {
    let mut acct = state.cfg().account;
    if acct.mode != "microsoft" {
        return Err("Connecte-toi avec Microsoft pour importer tes skins et capes.".into());
    }
    let (_, uuid, token) = auth::session(&mut acct).await.map_err(err)?;
    state.edit(|c| c.account = acct)?;
    let profile = auth::mc_profile(&token).await.map_err(err)?;
    if !profile.id.eq_ignore_ascii_case(&uuid.replace('-', "")) {
        return Err("Le profil Microsoft ne correspond pas au compte connecté.".into());
    }
    let mut cosmetics = content::import_microsoft_cosmetics(&profile.id, &profile.skins, &profile.capes).await.map_err(err)?;
    let aliases = cosmetics["capes"].as_array().cloned().unwrap_or_default();
    let mut list = content::capes_list(&profile.id);
    for c in list.iter_mut() {
        if let Some(a) = aliases.iter().find(|x| x["id"] == c["id"]) { c["alias"] = a["alias"].clone(); }
    }
    cosmetics["capes"] = json!(list);
    Ok(cosmetics)
}

#[tauri::command]
fn capes_list(state: State<AppState>) -> Vec<Value> {
    let uuid = state.cfg().account.uuid.replace('-', "");
    content::capes_list(&uuid)
}

#[tauri::command]
async fn cape_apply(state: State<'_, AppState>, id: String) -> Res<()> {
    let mut acct = state.cfg().account;
    if acct.mode != "microsoft" {
        return Err("Connecte-toi avec Microsoft pour changer de cape.".into());
    }
    let (_, _, token) = auth::session(&mut acct).await.map_err(err)?;
    state.edit(|c| c.account = acct)?;
    content::cape_apply(&token, &id).await.map_err(err)?;
    push_cape("+");
    Ok(())
}

#[tauri::command]
async fn cape_remove(state: State<'_, AppState>) -> Res<()> {
    let mut acct = state.cfg().account;
    if acct.mode != "microsoft" {
        return Err("Connecte-toi avec Microsoft pour changer de cape.".into());
    }
    let (_, _, token) = auth::session(&mut acct).await.map_err(err)?;
    state.edit(|c| c.account = acct)?;
    content::cape_remove(&token).await.map_err(err)?;
    push_cape("-");
    Ok(())
}

#[tauri::command]
async fn cape_custom_import(app: AppHandle, state: State<'_, AppState>) -> Res<Value> {
    let files = pick_files(&app, "Cape", &["png"]).await;
    let Some(f) = files.first() else { return Ok(Value::Null) };
    let name = content::custom_cape_import(f).map_err(err)?;
    state.edit(|c| { c.extra.insert("custom_cape".into(), json!({"file": name, "enabled": true})); })?;
    Ok(json!(name))
}

#[tauri::command]
fn cape_custom_data(file: String) -> Res<String> {
    use base64::Engine;
    if file.is_empty() || file.contains(['/', '\\']) { return Err("Nom de fichier invalide.".into()); }
    let b = std::fs::read(config::capes_dir().join(&file)).map_err(err)?;
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b)))
}

#[tauri::command]
fn cape_custom_list(state: State<AppState>) -> Value {
    let c = state.cfg();
    json!({"list": capes::list(&c), "active": c.extra.get("custom_cape").cloned().unwrap_or(Value::Null)})
}

#[tauri::command]
fn cape_custom_name(state: State<AppState>, file: String, name: String) -> Res<()> {
    let name = name.trim().to_string();
    state.edit(|c| capes::set_name(c, &file, if name.is_empty() { &file } else { &name }))
}

#[tauri::command]
fn cape_custom_select(state: State<AppState>, file: String) -> Res<()> { state.edit(|c| capes::select(c, &file))?; push_cape(&file); Ok(()) }

#[tauri::command]
fn cape_custom_delete(state: State<AppState>, file: String) -> Res<()> {
    let was = std::fs::read_to_string(config::capes_dir().join("_cape.txt")).unwrap_or_default();
    state.edit(|c| capes::delete(c, &file))?.map_err(err)?;
    if was.trim() == file { push_cape("+"); }
    Ok(())
}

/// Enregistre une cape générée par l'interface (PNG en base64), par exemple la cape Solvarix.
#[tauri::command]
fn cape_custom_save_png(state: State<AppState>, file: String, name: String, data: String) -> Res<()> {
    use base64::Engine;
    if file.is_empty() || file.contains(['/', '\\']) || !file.ends_with(".png") { return Err("Nom de fichier invalide.".into()); }
    let b = base64::engine::general_purpose::STANDARD.decode(data.trim_start_matches("data:image/png;base64,")).map_err(err)?;
    std::fs::create_dir_all(config::capes_dir()).map_err(err)?;
    std::fs::write(config::capes_dir().join(&file), b).map_err(err)?;
    state.edit(|c| { capes::set_name(c, &file, &name); capes::select(c, &file); })?;
    push_cape(&file);
    Ok(())
}

#[tauri::command]
fn cape_custom_off(state: State<AppState>) -> Res<()> {
    state.edit(|c| {
        let f = c.extra.get("custom_cape").and_then(|v| v.get("file")).cloned().unwrap_or(json!(""));
        c.extra.insert("custom_cape".into(), json!({"file": f, "enabled": false}));
    })?;
    push_cape("+");
    Ok(())
}

#[tauri::command]
fn ms_login_cancel(state: State<AppState>) {
    state.login_cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
fn logout(state: State<AppState>) -> Res<()> {
    state.edit(|c| {
        let a = &mut c.account;
        a.mode = "offline".into();
        a.token.clear();
        a.refresh.clear();
    })
}

#[tauri::command]
fn set_offline(state: State<AppState>, name: String, offline: bool) -> Res<()> {
    let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(16).collect();
    state.edit(|c| {
        if !name.is_empty() { c.account.offline_name = name; }
        if offline { c.account.mode = "offline".into(); } else if !c.account.refresh.is_empty() { c.account.mode = "microsoft".into(); }
    })
}

#[tauri::command]
fn set_client_id(state: State<AppState>, id: String) -> Res<()> {
    let id = id.trim().to_owned();
    if id.is_empty() {
        return Ok(());
    }
    state.edit(|c| c.account.client_id = id)
}

#[tauri::command]
async fn news(force: bool) -> Res<Value> {
    let c = content::cached_news();
    let fresh = c["ts"].as_f64().is_some_and(|t| chrono::Utc::now().timestamp() as f64 - t < 6.0 * 3600.0);
    if fresh && !force {
        return Ok(c);
    }
    match content::fetch_news().await {
        Ok(v) => Ok(v),
        Err(e) if c["news"].is_array() => { let mut c = c; c["error"] = json!(e.to_string()); Ok(c) }
        Err(e) => Err(err(e)),
    }
}

#[tauri::command]
async fn mr_search(state: State<'_, AppState>, name: String, query: String, kind: String, offset: u32) -> Res<Value> {
    let (_, i) = state.inst(&name)?;
    content::mr_search(&query, &kind, &i, offset).await.map_err(err)
}

#[tauri::command]
async fn mr_install(app: AppHandle, state: State<'_, AppState>, name: String, pid: String, kind: String) -> Res<Vec<String>> {
    let (c, i) = state.inst(&name)?;
    let gd = if kind == "mod" {
        content::prepare_instance_mods(&c, &i).map_err(err)?;
        content::instance_content_dir(&c, &i)
    } else { c.gamedir(&i) };
    content::mr_install(&pid, &kind, &i, &gd, &Reporter::new(app)).await.map_err(err)
}

#[tauri::command]
async fn mr_update_all(app: AppHandle, state: State<'_, AppState>, name: String, kind: String) -> Res<Vec<String>> {
    let (c, i) = state.inst(&name)?;
    let gd = if kind == "mod" {
        content::prepare_instance_mods(&c, &i).map_err(err)?;
        content::instance_content_dir(&c, &i)
    } else { c.gamedir(&i) };
    content::mr_update_all(&kind, &i, &gd, &Reporter::new(app)).await.map_err(err)
}

/// Clé de stockage des tags personnels (réglage libre `file_tags` de config.json)
fn tag_key(name: &str, kind: &str, file: &str) -> String {
    format!("{name}/{kind}/{file}")
}

/// Tags personnels posés sur un mod/pack/shader, pour organiser sa bibliothèque (ex : "survie, perf")
#[tauri::command]
fn file_tags_get(state: State<AppState>, name: String, kind: String) -> Res<HashMap<String, String>> {
    let c = state.cfg();
    let prefix = format!("{name}/{kind}/");
    Ok(c.extra.get("file_tags").and_then(Value::as_object).into_iter().flatten()
        .filter_map(|(k, v)| k.strip_prefix(&prefix).map(|f| (f.to_owned(), v.as_str().unwrap_or("").to_owned())))
        .collect())
}

#[tauri::command]
fn file_tag_set(state: State<AppState>, name: String, kind: String, file: String, tags: String) -> Res<()> {
    state.edit(|c| {
        let map = c.extra.entry("file_tags").or_insert_with(|| json!({})).as_object_mut().unwrap();
        let key = tag_key(&name, &kind, &file);
        if tags.trim().is_empty() { map.remove(&key); } else { map.insert(key, json!(tags.trim())); }
    })
}

#[tauri::command]
fn local_files(state: State<AppState>, name: String, kind: String) -> Res<Value> {
    let (c, i) = state.inst(&name)?;
    let gd = if kind == "mod" {
        content::prepare_instance_mods(&c, &i).map_err(err)?;
        content::instance_content_dir(&c, &i)
    } else { c.gamedir(&i) };
    serde_json::to_value(content::local_files(&gd, &kind)).map_err(err)
}

#[tauri::command]
fn toggle_file(state: State<AppState>, name: String, kind: String, file: String) -> Res<()> {
    let (c, i) = state.inst(&name)?;
    let gd = if kind == "mod" {
        content::prepare_instance_mods(&c, &i).map_err(err)?;
        content::instance_content_dir(&c, &i)
    } else { c.gamedir(&i) };
    content::toggle_file(&gd, &kind, &file).map_err(err)
}

#[tauri::command]
fn delete_file(state: State<AppState>, name: String, kind: String, file: String) -> Res<()> {
    let (c, i) = state.inst(&name)?;
    let gd = if kind == "mod" {
        content::prepare_instance_mods(&c, &i).map_err(err)?;
        content::instance_content_dir(&c, &i)
    } else { c.gamedir(&i) };
    content::delete_file(&gd, &kind, &file).map_err(err)
}

async fn pick_files(app: &AppHandle, label: &str, ext: &[&str]) -> Vec<PathBuf> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().add_filter(label, ext).pick_files(move |f| { let _ = tx.send(f); });
    rx.await.ok().flatten().unwrap_or_default().into_iter().filter_map(|f| f.into_path().ok()).collect()
}

#[tauri::command]
async fn bedrock_info() -> Res<bedrock::Info> {
    tokio::task::spawn_blocking(bedrock::info).await.map_err(err)
}

#[tauri::command]
fn bedrock_play(edition: String, server: Option<String>) -> Res<()> {
    bedrock::play(&edition, server.as_deref())
}

#[tauri::command]
fn bedrock_open(edition: String, sub: String) -> Res<()> {
    bedrock::open_dir(&edition, &sub)
}

#[tauri::command]
fn bedrock_store(edition: String) -> Res<()> {
    bedrock::store(&edition)
}

#[tauri::command]
async fn bedrock_import(app: AppHandle) -> Res<usize> {
    let files = pick_files(&app, "Bedrock", &["mcworld", "mcpack", "mcaddon", "mctemplate"]).await;
    bedrock::import(&files)
}

#[tauri::command]
async fn add_files(app: AppHandle, state: State<'_, AppState>, name: String, kind: String) -> Res<usize> {
    let (c, i) = state.inst(&name)?;
    if kind == "mod" {
        content::prepare_instance_mods(&c, &i).map_err(err)?;
    }
    let ext: &[&str] = if kind == "mod" { &["jar"] } else { &["zip"] };
    let files = pick_files(&app, "Fichiers", ext).await;
    let gd = if kind == "mod" { content::instance_content_dir(&c, &i) } else { c.gamedir(&i) };
    content::add_files(&gd, &kind, &files).map_err(err)
}

#[tauri::command]
async fn backup_worlds(state: State<'_, AppState>, name: String) -> Res<Option<String>> {
    let (c, i) = state.inst(&name)?;
    let g = c.gamedir(&i);
    tokio::task::spawn_blocking(move || content::backup_worlds(&i.name, &g, 0)).await.map_err(err)?
        .map(|p| p.map(|p| p.display().to_string())).map_err(err)
}

#[tauri::command]
fn skins_list() -> Vec<Value> {
    content::skins_list()
}

#[tauri::command]
async fn skin_import(app: AppHandle) -> Res<()> {
    let files = pick_files(&app, "Skin", &["png"]).await;
    content::skin_import(&files).map_err(err)
}

/// Enregistre un skin acheté en boutique (PNG base64) sans l'équiper.
#[tauri::command]
fn skin_save_png(file: String, data: String, variant: String) -> Res<()> {
    content::skin_save_png(&file, &data, &variant).map_err(err)
}

/// Skin de la semaine : le skin d'un joueur du launcher (pseudo + PNG), via le site.
#[tauri::command]
async fn skin_week() -> Res<Value> {
    update::skin_week().await.map_err(err)
}

/// Partage (ou retire) ton skin pour qu'il puisse devenir « skin de la semaine ». Le jeton est généré une fois et reste local.
#[tauri::command]
async fn skin_share(state: State<'_, AppState>, enable: bool, file: String) -> Res<()> {
    let cfg = state.cfg();
    let name = if cfg.account.mode == "microsoft" { cfg.account.username.clone() } else { cfg.account.offline_name.clone() };
    if name.is_empty() { return Err("Choisis d'abord un pseudo (Paramètres > Comptes).".into()); }
    let token = match cfg.extra.get("skin_token").and_then(Value::as_str) {
        Some(t) if t.len() >= 16 => t.to_owned(),
        _ => {
            let t = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
            state.edit(|c| { c.extra.insert("skin_token".into(), Value::String(t.clone())); })?;
            t
        }
    };
    if !enable { return update::skin_share(&name, &token, None).await.map_err(err); }
    let (b64, variant) = content::skin_read_b64(&file).map_err(err)?;
    update::skin_share(&name, &token, Some((&b64, &variant))).await.map_err(err)
}

#[tauri::command]
fn skin_remove(file: String) -> Res<()> {
    content::skin_remove(&file).map_err(err)
}

#[tauri::command]
async fn skin_apply(state: State<'_, AppState>, file: String, variant: String) -> Res<()> {
    let mut acct = state.cfg().account;
    if acct.mode != "microsoft" {
        content::skin_meta_set(&file, &variant).map_err(err)?; // appliqué en jeu via SolvarixSync (26.2+)
        sync::send_current(&format!("skin {variant} {file}"));
        return Err("Skin enregistré pour le jeu (SolvarixSync). Connecte-toi avec Microsoft (Paramètres > Comptes) pour qu'il soit aussi visible des autres joueurs.".into());
    }
    let (_, _, token) = auth::session(&mut acct).await.map_err(err)?;
    state.edit(|c| c.account = acct)?;
    content::skin_apply(&token, &file, &variant).await.map_err(err)?;
    content::skin_meta_set(&file, &variant).map_err(err)?;
    sync::send_current(&format!("skin {variant} {file}")); // jeu en cours : recharge le skin équipé
    Ok(())
}

/// Cape choisie dans le launcher -> fichier partagé `capes/_cape.txt` (lu par le mod) + message au jeu en cours.
/// "+" = cape du compte, "-" = aucune cape, sinon nom du fichier.
fn push_cape(sel: &str) {
    let f = config::capes_dir().join("_cape.txt");
    let _ = std::fs::create_dir_all(config::capes_dir());
    if sel == "+" { let _ = std::fs::remove_file(&f); } else { let _ = std::fs::write(&f, sel); }
    sync::send_current(&format!("cape {sel}"));
}

/// Fonctions payantes du mod (boutique) : lecteur de musique, vestiaire de skins, puis les extras (neige, guirlande, tableau de bord).
/// L'interface les met à jour à chaque achat. Les anciens jars lisent seulement les 2 premiers indicateurs et ignorent le reste.
static PERMS: Mutex<[bool; 12]> = Mutex::new([false; 12]);

fn perm_line() -> String {
    let p = PERMS.lock().unwrap();
    format!("perm {}", p.iter().map(|b| (*b as u8).to_string()).collect::<Vec<_>>().join(" "))
}

#[tauri::command]
/// `more` : effets de saison (feuilles, chauves-souris, toiles, pétales, lucioles, cœurs, confettis), dans cet ordre ; l'interface ne les active que pendant leur saison.
fn sx_perms(music: bool, skins: bool, snow: Option<bool>, lights: Option<bool>, dash: Option<bool>, more: Option<Vec<bool>>) {
    let mut p = [false; 12];
    p[..5].copy_from_slice(&[music, skins, snow.unwrap_or(false), lights.unwrap_or(false), dash.unwrap_or(false)]);
    for (i, b) in more.unwrap_or_default().into_iter().take(7).enumerate() { p[5 + i] = b; }
    *PERMS.lock().unwrap() = p;
    sync::send_current(&perm_line());
}

pub fn run() {
    config::ensure_dirs();
    if let Err(e) = content::recover_mod_stage() { eprintln!("restauration des mods ignorée : {e}"); }
    sync::cleanup_all(&Config::load());
    net::set_limit_kbps(Config::load().extra.get("download_limit_kbps").and_then(Value::as_u64).unwrap_or(0));
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .on_window_event(|window, event| {
            // Option « garder le launcher ouvert en arrière-plan » : la croix masque la fenêtre au lieu de quitter.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" && Config::load().opt_bool("keep_background", false) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .manage(AppState {
            cfg: Mutex::new(Config::load()), playing: AtomicBool::new(false), kill: Notify::new(),
            login_cancel: AtomicBool::new(false), discord: discord::Presence::default(), playing_name: Mutex::new(None),
        })
        .setup(|app| {
            servers::spawn_favorite_watcher(app.handle().clone());
            // Icône dans la zone de notification : ouvre le launcher masqué, ou le quitte.
            {
                let open = tauri::menu::MenuItem::with_id(app, "open", "Ouvrir Solvarix", true, None::<&str>)?;
                let quit = tauri::menu::MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
                let menu = tauri::menu::Menu::with_items(app, &[&open, &quit])?;
                let icon = app.default_window_icon().cloned().ok_or("icône absente")?;
                tauri::tray::TrayIconBuilder::with_id("solvarix-main")
                    .icon(icon)
                    .tooltip("Solvarix")
                    .menu(&menu)
                    .show_menu_on_left_click(false)
                    .on_menu_event(|app, e| match e.id().as_ref() {
                        "open" => { let _ = show_main_window(app.clone()); }
                        "quit" => app.exit(0),
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, e| {
                        if let tauri::tray::TrayIconEvent::Click { button: tauri::tray::MouseButton::Left, .. } = e {
                            let _ = show_main_window(tray.app_handle().clone());
                        }
                    })
                    .build(app)?;
            }
            mcp::autostart(app.handle()); // serveur MCP (si activé dans Paramètres)
            tauri::async_runtime::spawn(solvarix_loader::startup_update()); // nouvelle release du loader ? mise à jour silencieuse
            // Discord : « Dans le launcher » dès l'ouverture (hors thread UI : la connexion IPC peut être lente)
            let h = app.handle().clone();
            std::thread::spawn(move || {
                let st = h.state::<AppState>();
                if Config::load().opt_bool("discord_rpc", true) { st.discord.idle(); }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            accounts::accounts_list, accounts::account_add_offline, accounts::account_switch, accounts::account_remove, accounts::account_slot_buy,
            get_state, resource_stats, set_option, open_url, update_check, update_install, versions, loader_versions, create_instance, update_instance, delete_instance,
            select_instance, official_versions, title_assets, hero_shots, hero_shot, add_official, open_folder, open_dir, play, kill_game, preinstall,
            verify_files, verify_all_files, miniplayer_state, open_miniplayer, show_main_window,
            bedrock_info, bedrock_play, bedrock_open, bedrock_store, bedrock_import,
            ms_login_start, ms_login_poll, mc_cosmetics_sync, capes_list, cape_apply, cape_remove, cape_custom_import, cape_custom_off,
            music::music_status, music::music_save_ids, music::music_link, music::music_unlink, music::music_audio_tick, music::music_audio_ended, mc_import, cape_custom_list, cape_custom_data, cape_custom_name, cape_custom_select, cape_custom_delete, cape_custom_save_png, ms_login_cancel, logout, set_offline, set_client_id, news,
            mr_search, mr_install, mr_update_all, local_files, toggle_file, delete_file, add_files, backup_worlds,
            file_tags_get, file_tag_set,
            skins_list, skin_import, skin_remove, skin_apply, skin_save_png, skin_week, skin_share,
            mods::mods_check, mods::mods_alternatives, mods::mod_from_url, mods::mod_parse_url, mods::mod_detail, mods::mods_info,
            mods::cf_search, mods::team_mods, mods::cf_install, mods::cf_update_all,
            servers::srv_list, servers::srv_add, servers::srv_remove, servers::srv_ping, servers::srv_to_game,
            modpacks::mp_search, modpacks::mp_install, modpacks::mp_import, modpacks::mp_list,
            paladium::pal_info, paladium::pal_open, paladium::pal_open_dir, paladium::pal_pick_exe, paladium::pal_add, paladium::pal_remove,
            paladium::pal_install,
            host::host_versions, host::host_list, host::host_select, host::host_create, host::host_settings, host::host_props, host::host_delete,
            host::host_open_dir, host::host_start, host::host_stop, host::host_cmd, host::host_addr, host::host_upnp, host::host_firewall,
            host::host_backup,
            tools::worlds_list, tools::worlds_sizes, tools::world_open, tools::world_backup, tools::world_backups, tools::world_restore,
            tools::world_duplicate, tools::world_delete, tools::world_import,
            tools::shots_list, tools::shot_set_group, tools::shot_read, tools::shots_delete,
            tools::shot_reveal, tools::perf_analyze, tools::perf_apply, tools::perf_clean, tools::make_shortcut, tools::take_play_arg,
            tools::opts_read, tools::opts_write, tools::opts_open, tools::inst_export, tools::inst_import, tools::inst_duplicate,
            tools::gallery_fetch, tools::gallery_list, tools::gallery_read, doctor::stats_info, doctor::doctor_run, tools::doctor_export,
            boost::boost_levels, boost::boost_apply, boost::boost_restore, boost::power_high,
            boost::reco_profile_get, boost::reco_profile_set, boost::reco_build, sx_perms,
            mcp::mcp_info, mcp::mcp_configure, mcp::mcp_set_opts, mcp::mcp_regen_token, mcp::mcp_result,
        ])
        .run(tauri::generate_context!())
        .expect("erreur au démarrage de Solvarix");
}
