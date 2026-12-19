//! Construction de la ligne de commande Java et exécution de Minecraft.
use anyhow::{anyhow, Result};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::Notify;

use crate::config::{APP, VERSION};
use crate::install::{self, rules_ok};
use crate::net::Reporter;

pub struct LaunchOpts<'a> {
    pub mc: &'a Path,
    pub id: &'a str,
    pub version: &'a Value,
    pub java: &'a Path,
    pub gamedir: &'a Path,
    pub username: &'a str,
    pub uuid: &'a str,
    pub token: &'a str,
    pub ram: u32,
    pub jvm_extra: &'a str,
    pub server: &'a str,
    pub world: Option<&'a str>,
}

fn extract_natives(natives: &[(PathBuf, Vec<String>)], dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    for (jar, exclude) in natives {
        let Ok(f) = std::fs::File::open(jar) else { continue };
        let Ok(mut z) = zip::ZipArchive::new(f) else { continue };
        for i in 0..z.len() {
            let mut e = z.by_index(i)?;
            let name = e.name().to_owned();
            if e.is_dir() || exclude.iter().any(|x| name.starts_with(x.as_str())) {
                continue;
            }
            let Some(file) = Path::new(&name).file_name() else { continue };
            let dst = dir.join(file);
            if dst.exists() {
                continue;
            }
            let mut buf = Vec::new();
            e.read_to_end(&mut buf)?;
            std::fs::write(dst, buf)?;
        }
    }
    Ok(())
}

/// Arguments au format moderne : chaînes ou {rules, value} (value = chaîne ou liste)
fn collect_args(list: Option<&Value>, feature: &dyn Fn(&str) -> bool, out: &mut Vec<String>) {
    for a in list.and_then(Value::as_array).into_iter().flatten() {
        match a {
            Value::String(s) => out.push(s.clone()),
            Value::Object(o) => {
                if !rules_ok(o.get("rules"), feature) {
                    continue;
                }
                match o.get("value") {
                    Some(Value::String(s)) => out.push(s.clone()),
                    Some(Value::Array(v)) => out.extend(v.iter().filter_map(Value::as_str).map(str::to_owned)),
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn substitute(arg: &str, vars: &HashMap<&str, String>) -> String {
    if !arg.contains("${") {
        return arg.to_owned();
    }
    let mut s = arg.to_owned();
    for (k, v) in vars {
        let key = format!("${{{k}}}");
        if s.contains(&key) {
            s = s.replace(&key, v);
        }
    }
    s
}

pub fn build_command(o: &LaunchOpts) -> Result<Vec<String>> {
    let v = o.version;
    let libs = install::libraries(o.mc, v);
    let natives_dir = install::version_dir(o.mc, o.id).join("natives");
    extract_natives(&libs.natives, &natives_dir)?;

    let jar_id = v["_jar"].as_str().unwrap_or(o.id);
    let mut cp: Vec<String> = libs.classpath.iter().map(|p| p.display().to_string()).collect();
    cp.push(install::version_dir(o.mc, jar_id).join(format!("{jar_id}.jar")).display().to_string());
    let sep = if cfg!(windows) { ";" } else { ":" };

    let assets_root = o.mc.join("assets");
    let idx = install::read_asset_index(o.mc, v);
    let assets_id = idx.as_ref().map(|i| i.id.clone()).unwrap_or_else(|| "legacy".into());
    let game_assets = idx.as_ref().and_then(|i| install::copy_legacy_assets(o.mc, i, o.gamedir))
        .unwrap_or_else(|| assets_root.join("virtual/legacy"));

    let server = if o.world.is_some() { "" } else { o.server.trim() };
    let server_full = if server.is_empty() || server.contains(':') { server.to_owned() } else { format!("{server}:25565") };
    let quick_mp = !server.is_empty();
    let quick_sp = o.world.is_some();
    let feature = move |f: &str| (f == "is_quick_play_multiplayer" && quick_mp) || (f == "is_quick_play_singleplayer" && quick_sp);

    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("auth_player_name", o.username.into());
    vars.insert("version_name", o.id.into());
    vars.insert("game_directory", o.gamedir.display().to_string());
    vars.insert("assets_root", assets_root.display().to_string());
    vars.insert("game_assets", game_assets.display().to_string());
    vars.insert("assets_index_name", assets_id);
    vars.insert("auth_uuid", o.uuid.replace('-', ""));
    vars.insert("auth_access_token", o.token.into());
    vars.insert("auth_session", format!("token:{}:{}", o.token, o.uuid.replace('-', "")));
    vars.insert("auth_xuid", "0".into());
    vars.insert("clientid", "0".into());
    vars.insert("user_type", if o.token == "0" { "legacy".into() } else { "msa".into() });
    vars.insert("user_properties", "{}".into());
    vars.insert("version_type", v["type"].as_str().unwrap_or("release").into());
    vars.insert("natives_directory", natives_dir.display().to_string());
    vars.insert("launcher_name", APP.into());
    vars.insert("launcher_version", VERSION.into());
    vars.insert("classpath", cp.join(sep));
    vars.insert("classpath_separator", sep.into());
    vars.insert("library_directory", o.mc.join("libraries").display().to_string());
    vars.insert("quickPlayMultiplayer", server_full.clone());
    vars.insert("quickPlaySingleplayer", o.world.unwrap_or_default().into());

    let mut args: Vec<String> = vec![o.java.display().to_string()];
    args.push(format!("-Xmx{}M", o.ram));
    args.push(format!("-Xms{}M", o.ram.min(1024)));
    args.extend(o.jvm_extra.split_whitespace().map(str::to_owned));

    match v.pointer("/arguments/jvm") {
        Some(j) => collect_args(Some(j), &feature, &mut args),
        None => {
            if cfg!(windows) {
                args.push("-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump".into());
            }
            args.extend(["-Djava.library.path=${natives_directory}", "-Dminecraft.launcher.brand=${launcher_name}",
                         "-Dminecraft.launcher.version=${launcher_version}", "-cp", "${classpath}"].map(String::from));
        }
    }
    if let Some(l) = v.pointer("/logging/client") {
        if let (Some(a), Some(fid)) = (l["argument"].as_str(), l.pointer("/file/id").and_then(Value::as_str)) {
            let p = o.mc.join("assets/log_configs").join(fid);
            if p.exists() {
                args.push(a.replace("${path}", &p.display().to_string()));
            }
        }
    }
    args.push(v["mainClass"].as_str().ok_or_else(|| anyhow!("mainClass manquant dans {}", o.id))?.to_owned());

    let mut game = Vec::new();
    match v.pointer("/arguments/game") {
        Some(g) => collect_args(Some(g), &feature, &mut game),
        None => game.extend(v["minecraftArguments"].as_str().unwrap_or("").split_whitespace().map(str::to_owned)),
    }
    let has_quick_play = v.pointer("/arguments/game").is_some_and(|g| g.to_string().contains("quickPlayMultiplayer"));
    let has_quick_play_single = v.pointer("/arguments/game").is_some_and(|g| g.to_string().contains("quickPlaySingleplayer"));
    if quick_sp && !has_quick_play_single {
        return Err(anyhow!("Cette version de Minecraft ne prend pas en charge le lancement direct d'un monde."));
    }
    if quick_mp && !has_quick_play {
        let (h, p) = server_full.rsplit_once(':').unwrap_or((&server_full, "25565"));
        game.extend(["--server".into(), h.to_owned(), "--port".into(), p.to_owned()]);
    }
    args.extend(game);
    Ok(args.iter().map(|a| substitute(a, &vars)).collect())
}

fn attr<'a>(tag: &'a str, name: &str) -> &'a str {
    let key = format!(" {name}=\"");
    tag.find(&key).and_then(|i| tag[i + key.len()..].split('"').next()).unwrap_or("")
}

fn cdata(s: &str) -> &str {
    s.find("<![CDATA[").and_then(|i| s[i + 9..].rfind("]]>").map(|j| &s[i + 9..i + 9 + j])).unwrap_or("")
}

#[cfg(test)]
pub(crate) mod tests_api {
    pub(crate) use super::Log4jText;
}

/// La config de logs officielle écrit en XML (log4j:Event) : on la remet en texte « [heure] [thread/NIVEAU]: message »
#[derive(Default)]
pub(crate) struct Log4jText {
    buf: Option<String>,
}

impl Log4jText {
    pub(crate) fn feed(&mut self, line: &str) -> Option<String> {
        if let Some(b) = &mut self.buf {
            b.push_str(line);
            b.push('\n');
            if !line.contains("</log4j:Event>") {
                return None;
            }
            let ev = self.buf.take().unwrap();
            let head = &ev[..ev.find('>').unwrap_or(ev.len())];
            let ms: i64 = attr(head, "timestamp").parse().unwrap_or(0);
            let time = chrono::DateTime::from_timestamp_millis(ms).map(|t| t.with_timezone(&chrono::Local).format("%H:%M:%S").to_string()).unwrap_or_default();
            let msg_part = ev.split("<log4j:Throwable>").next().unwrap_or(&ev);
            let mut out = format!("[{time}] [{}/{}]: {}", attr(head, "thread"), attr(head, "level"), cdata(msg_part));
            if let Some(t) = ev.split("<log4j:Throwable>").nth(1) {
                out.push('\n');
                out.push_str(cdata(t).trim_end());
            }
            return Some(out);
        }
        if line.trim_start().starts_with("<log4j:Event") {
            self.buf = Some(String::new());
            return self.feed(line);
        }
        Some(line.to_owned())
    }
}

/// Lance le jeu et relaie sa sortie dans la console jusqu'à la fermeture. Retourne le code de sortie.
pub async fn run(cmd: Vec<String>, gamedir: &Path, rep: &Reporter, kill: &Notify) -> Result<i32> {
    std::fs::create_dir_all(gamedir)?;
    let mut c = tokio::process::Command::new(&cmd[0]);
    c.args(&cmd[1..]).current_dir(gamedir).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null()).kill_on_drop(false);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = c.spawn().map_err(|e| anyhow!("Impossible de démarrer Java ({}) : {e}", cmd[0]))?;
    let pipe = |r: Box<dyn tokio::io::AsyncRead + Unpin + Send>, rep: Reporter| {
        tokio::spawn(async move {
            let mut lines = BufReader::new(r).lines();
            let mut fmt = Log4jText::default();
            while let Ok(Some(l)) = lines.next_line().await {
                if let Some(text) = fmt.feed(&l) {
                    rep.log(&text);
                }
            }
        })
    };
    let a = child.stdout.take().map(|s| pipe(Box::new(s), rep.clone()));
    let b = child.stderr.take().map(|s| pipe(Box::new(s), rep.clone()));
    let code = tokio::select! {
        s = child.wait() => s?.code().unwrap_or(-1),
        _ = kill.notified() => {
            let _ = child.kill().await;
            rep.log("Minecraft arrêté depuis le launcher.");
            -1
        }
    };
    for h in [a, b].into_iter().flatten() {
        let _ = h.await;
    }
    Ok(code)
}
