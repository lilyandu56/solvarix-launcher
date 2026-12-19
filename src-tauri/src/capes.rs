//! Capes personnalisées pour TOUTES les versions de Minecraft (port du launcher Python).
//! Le jeu est lancé avec authlib-injector (agent Java) qui pointe vers un petit serveur local (127.0.0.1) : il relaie tout à Mojang
//! (connexion, serveurs, chat) et ajoute seulement la cape choisie au profil du joueur. Visible par le joueur uniquement
//! (comme OptiFine) : Mojang ne distribue que ses propres capes aux autres joueurs.
use anyhow::{anyhow, Result};
use base64::Engine;
use serde_json::{json, Value};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU16, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::config::{self, Config};

static PORT: AtomicU16 = AtomicU16::new(0);
static CUR: Mutex<(String, String)> = Mutex::new((String::new(), String::new())); // (uuid sans tirets, fichier de cape)

pub fn jar_path() -> std::path::PathBuf { config::root().join("authlib-injector.jar") }

async fn ensure_jar() -> Result<String> {
    let jar = jar_path();
    if jar.metadata().map(|m| m.len() > 10_000).unwrap_or(false) { return Ok(jar.to_string_lossy().into_owned()); }
    let http = reqwest::Client::builder().user_agent("SolvarixLauncher").timeout(std::time::Duration::from_secs(60)).build()?;
    let rel: Value = http.get("https://api.github.com/repos/yushijinhun/authlib-injector/releases/latest").send().await?.json().await?;
    let url = rel["assets"].as_array().and_then(|a| a.iter().find(|x| x["name"].as_str().map(|n| n.ends_with(".jar")).unwrap_or(false)))
        .and_then(|x| x["browser_download_url"].as_str()).ok_or_else(|| anyhow!("authlib-injector introuvable"))?.to_string();
    let bytes = http.get(url).send().await?.bytes().await?;
    if let Some(p) = jar.parent() { std::fs::create_dir_all(p)?; }
    std::fs::write(&jar, &bytes)?;
    Ok(jar.to_string_lossy().into_owned())
}

/// Arguments JVM à ajouter au lancement (chaîne vide si aucune cape perso active).
pub async fn prepare(cfg: &Config, uuid: &str) -> Result<String> {
    let cc = cfg.extra.get("custom_cape").cloned().unwrap_or(Value::Null);
    let file = cc["file"].as_str().unwrap_or("").to_string();
    if !(cc["enabled"].as_bool().unwrap_or(false) && !file.is_empty() && config::capes_dir().join(&file).is_file()) { return Ok(String::new()); }
    let jar = ensure_jar().await?;
    *CUR.lock().unwrap() = (uuid.replace('-', "").to_lowercase(), file);
    if PORT.load(Ordering::SeqCst) == 0 {
        let l = TcpListener::bind("127.0.0.1:0").await?;
        PORT.store(l.local_addr()?.port(), Ordering::SeqCst);
        tokio::spawn(async move { loop { if let Ok((s, _)) = l.accept().await { tokio::spawn(async move { let _ = handle(s).await; }); } } });
    }
    Ok(format!("-javaagent:{}=http://127.0.0.1:{} -Dauthlibinjector.noShowServerName", jar, PORT.load(Ordering::SeqCst)))
}

async fn reply(s: &mut TcpStream, code: u16, body: &[u8], ctype: &str, extra: &[(String, String)]) -> Result<()> {
    let mut h = format!("HTTP/1.1 {code} X\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n", body.len());
    for (k, v) in extra { h.push_str(&format!("{k}: {v}\r\n")); }
    h.push_str("\r\n");
    s.write_all(h.as_bytes()).await?; s.write_all(body).await?; s.flush().await?;
    Ok(())
}

fn host_ok(h: &str) -> bool { ["mojang.com", "minecraftservices.com", "minecraft.net"].iter().any(|d| h == *d || h.ends_with(&format!(".{d}"))) }

async fn handle(mut s: TcpStream) -> Result<()> {
    let mut buf = Vec::new(); let mut tmp = [0u8; 4096]; let hend;
    loop {
        let n = s.read(&mut tmp).await?; if n == 0 { return Ok(()); }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") { hend = i + 4; break; }
        if buf.len() > 65536 { return Ok(()); }
    }
    let head = String::from_utf8_lossy(&buf[..hend]).to_string();
    let mut lines = head.split("\r\n");
    let mut rl = lines.next().unwrap_or("").split(' ');
    let (method, path) = (rl.next().unwrap_or("GET").to_string(), rl.next().unwrap_or("/").to_string());
    let headers: Vec<(String, String)> = lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect();
    let clen: usize = headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("content-length")).and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
    let mut body = buf[hend..].to_vec();
    while body.len() < clen { let n = s.read(&mut tmp).await?; if n == 0 { break; } body.extend_from_slice(&tmp[..n]); }

    let (port, (uuid, file)) = (PORT.load(Ordering::SeqCst), CUR.lock().unwrap().clone());
    if path == "/" || path.is_empty() {
        let meta = json!({"meta": {"serverName": "SolvarixLauncher", "implementationName": "solvarix-capes", "implementationVersion": "1"},
            "skinDomains": ["127.0.0.1", "localhost", "textures.minecraft.net", ".minecraft.net", ".mojang.com"]});
        return reply(&mut s, 200, meta.to_string().as_bytes(), "application/json", &[]).await;
    }
    if let Some(name) = path.strip_prefix("/textures/") {
        let ok = !name.is_empty() && name.ends_with(".png") && name.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c));
        return match (ok, ok.then(|| std::fs::read(config::capes_dir().join(name)))) {
            (true, Some(Ok(b))) => reply(&mut s, 200, &b, "image/png", &[]).await,
            _ => reply(&mut s, 404, b"", "text/plain", &[]).await,
        };
    }
    let (up, kind) = if let Some(r) = path.strip_prefix("/https/") {
        let (h, p) = r.split_once('/').map(|(h, p)| (h, format!("/{p}"))).unwrap_or((r, "/".into()));
        if !host_ok(h) { return reply(&mut s, 404, b"", "text/plain", &[]).await; }
        (format!("https://{h}{p}"), if h.starts_with("sessionserver") { "sessionserver" } else { "" })
    } else {
        let t = path.trim_start_matches('/'); let (k, rest) = t.split_once('/').map(|(k, p)| (k, format!("/{p}"))).unwrap_or((t, "/".into()));
        let base = match k { "sessionserver" => "https://sessionserver.mojang.com", "authserver" => "https://authserver.mojang.com", "api" => "https://api.mojang.com",
            "minecraftservices" => "https://api.minecraftservices.com", _ => return reply(&mut s, 404, b"", "text/plain", &[]).await };
        (format!("{base}{rest}"), k)
    };
    let http = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(std::time::Duration::from_secs(30)).build()?;
    let mut rq = http.request(reqwest::Method::from_bytes(method.as_bytes())?, &up);
    for (k, v) in &headers { if !["host", "content-length", "accept-encoding", "connection"].contains(&k.to_lowercase().as_str()) { rq = rq.header(k, v); } }
    if !body.is_empty() { rq = rq.body(body); }
    let r = rq.send().await?;
    let (code, ctype) = (r.status().as_u16(), r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("application/json").to_string());
    let extra: Vec<(String, String)> = r.headers().iter().filter(|(k, _)| ["location", "retry-after"].contains(&k.as_str()))
        .filter_map(|(k, v)| v.to_str().ok().map(|v| (k.to_string(), v.to_string()))).collect();
    let mut out = r.bytes().await?.to_vec();
    if kind == "sessionserver" && code == 200 && path.contains("/session/minecraft/profile/") && !file.is_empty() {
        if let Some(o) = with_cape(&out, &uuid, port, &file) { out = o; }
    }
    reply(&mut s, code, &out, &ctype, &extra).await
}

fn with_cape(raw: &[u8], uuid: &str, port: u16, file: &str) -> Option<Vec<u8>> {
    let mut d: Value = serde_json::from_slice(raw).ok()?;
    if d["id"].as_str()?.replace('-', "").to_lowercase() != uuid { return None; }
    let b64 = base64::engine::general_purpose::STANDARD;
    for pr in d["properties"].as_array_mut()? {
        if pr["name"] == "textures" {
            let mut t: Value = serde_json::from_slice(&b64.decode(pr["value"].as_str()?).ok()?).ok()?;
            if !t["textures"].is_object() { t["textures"] = json!({}); }
            t["textures"]["CAPE"] = json!({"url": format!("http://127.0.0.1:{port}/textures/{file}")});
            pr["value"] = json!(b64.encode(t.to_string()));
            if let Some(o) = pr.as_object_mut() { o.remove("signature"); }
        }
    }
    serde_json::to_vec(&d).ok()
}

fn list_raw(cfg: &Config) -> Vec<Value> { cfg.extra.get("custom_capes").and_then(|v| v.as_array()).cloned().unwrap_or_default() }

/// Capes perso nommées ; les fichiers présents dans le dossier mais jamais nommés sont ajoutés avec leur nom de fichier.
pub fn list(cfg: &Config) -> Vec<Value> {
    let mut out = list_raw(cfg);
    let named: Vec<String> = out.iter().filter_map(|v| v["file"].as_str().map(str::to_owned)).collect();
    if let Some(f) = cfg.extra.get("custom_cape").and_then(|v| v["file"].as_str()) {
        if !f.is_empty() && !named.iter().any(|n| n == f) && config::capes_dir().join(f).is_file() { out.push(json!({"name": f.trim_end_matches(".png"), "file": f})); }
    }
    out.retain(|v| v["file"].as_str().map(|f| config::capes_dir().join(f).is_file()).unwrap_or(false));
    out
}
pub fn set_name(c: &mut Config, file: &str, name: &str) {
    let mut v = list(c); v.retain(|x| x["file"] != file); v.push(json!({"name": name, "file": file}));
    c.extra.insert("custom_capes".into(), json!(v));
}
pub fn select(c: &mut Config, file: &str) { c.extra.insert("custom_cape".into(), json!({"file": file, "enabled": true})); }
pub fn delete(c: &mut Config, file: &str) -> Result<()> {
    if file.is_empty() || file.contains(['/', '\\']) { return Err(anyhow!("Nom de fichier invalide.")); }
    let _ = std::fs::remove_file(config::capes_dir().join(file));
    let mut v = list(c); v.retain(|x| x["file"] != file);
    c.extra.insert("custom_capes".into(), json!(v));
    if c.extra.get("custom_cape").and_then(|x| x["file"].as_str()) == Some(file) { c.extra.insert("custom_cape".into(), json!({"file": "", "enabled": false})); }
    Ok(())
}
