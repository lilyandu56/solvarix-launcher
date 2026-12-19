//! Page Serveurs : ping Minecraft (Server List Ping) en direct, liste « Mes serveurs » (clé `servers` de config.json,
//! comme la version Python) et ajout d'un serveur à la liste Multijoueur du jeu (servers.dat).
//! Rejoindre en un clic = l'interface règle le champ `server` de l'instance le temps d'une partie (déjà géré par le lancement).
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::{err, nbt, AppState, Res};

/// Version de protocole annoncée (1.21) : les serveurs répondent au ping quelle que soit leur version
const PROTOCOL: i32 = 767;
const MAX_PACKET: usize = 4 << 20;

/// "hote[:port]" -> (hôte, port, port explicite ?)
pub fn parse_addr(a: &str) -> (String, u16, bool) {
    let a = a.trim();
    if let Some((h, p)) = a.rsplit_once(':') {
        if !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()) {
            if let Ok(p) = p.parse::<u16>() {
                return (h.to_owned(), p, true);
            }
        }
    }
    (a.to_owned(), 25565, false)
}

/// Même règle que la version Python : ^[a-z0-9][a-z0-9.-]*(:\d{1,5})?$ (après passage en minuscules)
pub fn valid_addr(a: &str) -> bool {
    let (host, port) = match a.rsplit_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (a, None),
    };
    let host_ok = host.bytes().next().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && host.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'.' || c == b'-');
    let port_ok = port.is_none_or(|p| (1..=5).contains(&p.len()) && p.bytes().all(|c| c.is_ascii_digit()));
    host_ok && port_ok
}

pub fn varint(n: i32) -> Vec<u8> {
    let mut n = n as u32;
    let mut out = Vec::with_capacity(5);
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            out.push(b);
            return out;
        }
        out.push(b | 0x80);
    }
}

/// Lit un VarInt dans `b` à partir de `*i` (avance `*i`)
pub fn read_varint(b: &[u8], i: &mut usize) -> Result<i32> {
    let mut n: u32 = 0;
    for k in 0..5 {
        let c = *b.get(*i).ok_or_else(|| anyhow!("varint tronqué"))?;
        *i += 1;
        n |= ((c & 0x7f) as u32) << (7 * k);
        if c & 0x80 == 0 {
            return Ok(n as i32);
        }
    }
    bail!("varint trop long")
}

/// Ajoute le préfixe de longueur d'un paquet
pub fn frame(body: &[u8]) -> Vec<u8> {
    let mut out = varint(body.len() as i32);
    out.extend_from_slice(body);
    out
}

/// Paquet Handshake (id 0) vers l'état « status » (1), déjà préfixé par sa longueur
pub fn handshake(host: &str, port: u16, protocol: i32) -> Vec<u8> {
    let mut b = vec![0x00];
    b.extend(varint(protocol));
    b.extend(varint(host.len() as i32));
    b.extend_from_slice(host.as_bytes());
    b.extend_from_slice(&port.to_be_bytes());
    b.extend(varint(1));
    frame(&b)
}

/// Status Request (id 0, sans contenu)
pub const STATUS_REQUEST: [u8; 2] = [0x01, 0x00];

/// Ping (id 1) avec une valeur de 8 octets que le serveur renvoie telle quelle
pub fn ping_packet(payload: i64) -> Vec<u8> {
    let mut b = vec![0x01];
    b.extend_from_slice(&payload.to_be_bytes());
    frame(&b)
}

/// Corps d'une réponse Status (id 0 + chaîne JSON) -> JSON
pub fn parse_status(body: &[u8]) -> Result<Value> {
    let mut i = 0;
    let id = read_varint(body, &mut i)?;
    if id != 0 {
        bail!("réponse inattendue (paquet {id})");
    }
    let n = read_varint(body, &mut i)?;
    let n = usize::try_from(n).map_err(|_| anyhow!("longueur invalide"))?;
    let s = body.get(i..i.checked_add(n).ok_or_else(|| anyhow!("longueur invalide"))?).ok_or_else(|| anyhow!("réponse tronquée"))?;
    Ok(serde_json::from_slice(s)?)
}

/// Texte d'un composant de chat (description du serveur), sans les codes couleur §x
pub fn flat_text(d: &Value) -> String {
    let raw = match d {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(flat_text).collect(),
        Value::Object(o) => {
            let mut s = o.get("text").map(|t| match t { Value::String(s) => s.clone(), x => x.to_string() }).unwrap_or_default();
            if let Some(e) = o.get("extra") {
                s.push_str(&flat_text(e));
            }
            s
        }
        _ => String::new(),
    };
    let mut out = String::with_capacity(raw.len());
    let mut skip = false;
    for c in raw.chars() {
        if skip {
            skip = false;
        } else if c == '§' {
            skip = true;
        } else {
            out.push(c);
        }
    }
    out
}

/// Résumé envoyé à l'interface
pub fn summarize(js: &Value, ms: u64) -> Value {
    let pl = &js["players"];
    let motd = flat_text(&js["description"]).split_whitespace().collect::<Vec<_>>().join(" ");
    let icon = js["favicon"].as_str().filter(|f| f.starts_with("data:image/png;base64,")).unwrap_or("");
    let sample: Vec<&str> = pl["sample"].as_array().into_iter().flatten().filter_map(|p| p["name"].as_str()).take(12).collect();
    json!({
        "online": true,
        "players": pl["online"].as_i64().unwrap_or(0),
        "max": pl["max"].as_i64().unwrap_or(0),
        "version": js["version"]["name"].as_str().unwrap_or(""),
        "motd": motd,
        "ping": ms,
        "icon": icon,
        "sample": sample,
    })
}

async fn read_varint_io(s: &mut TcpStream) -> Result<i32> {
    let mut n: u32 = 0;
    for k in 0..5 {
        let c = s.read_u8().await?;
        n |= ((c & 0x7f) as u32) << (7 * k);
        if c & 0x80 == 0 {
            return Ok(n as i32);
        }
    }
    bail!("varint trop long")
}

async fn read_packet(s: &mut TcpStream) -> Result<Vec<u8>> {
    let n = usize::try_from(read_varint_io(s).await?).map_err(|_| anyhow!("paquet invalide"))?;
    if n > MAX_PACKET {
        bail!("paquet trop gros");
    }
    let mut buf = vec![0; n];
    s.read_exact(&mut buf).await?;
    Ok(buf)
}

async fn slp(host: &str, port: u16, timeout: Duration) -> Result<Value> {
    let t0 = Instant::now();
    let mut s = tokio::time::timeout(timeout, TcpStream::connect((host, port))).await.map_err(|_| anyhow!("délai dépassé"))??;
    let _ = s.set_nodelay(true);
    let js = tokio::time::timeout(timeout * 2, async {
        s.write_all(&handshake(host, port, PROTOCOL)).await?;
        s.write_all(&STATUS_REQUEST).await?;
        let body = read_packet(&mut s).await?;
        parse_status(&body)
    }).await.map_err(|_| anyhow!("délai dépassé"))??;
    // latence : aller-retour du paquet Ping (sinon durée totale)
    let t1 = Instant::now();
    let lat = tokio::time::timeout(timeout, async {
        s.write_all(&ping_packet(chrono::Utc::now().timestamp_millis())).await?;
        read_packet(&mut s).await
    }).await;
    let ms = match lat {
        Ok(Ok(_)) => t1.elapsed().as_millis() as u64,
        _ => t0.elapsed().as_millis() as u64,
    };
    Ok(summarize(&js, ms))
}

/// Enregistrement SRV (_minecraft._tcp.hote) lu dans la sortie de nslookup (format Windows ou Unix)
pub fn parse_srv(out: &str) -> Option<(String, u16)> {
    let mut port = None;
    let mut host = None;
    for l in out.lines() {
        let l = l.trim();
        if let Some((k, v)) = l.split_once('=') {
            let (k, v) = (k.trim().to_lowercase(), v.trim());
            if k == "port" {
                port = v.parse::<u16>().ok();
            } else if k == "svr hostname" {
                host = Some(v.trim_end_matches('.').to_owned());
            } else if k.ends_with("service") {
                // Unix : "_minecraft._tcp.x  service = 0 5 25565 mc.x."
                let p: Vec<&str> = v.split_whitespace().collect();
                if p.len() == 4 {
                    return Some((p[3].trim_end_matches('.').to_owned(), p[2].parse().ok()?));
                }
            }
        }
    }
    Some((host.filter(|h| !h.is_empty())?, port?))
}

async fn srv_lookup(host: &str) -> Option<(String, u16)> {
    let mut c = tokio::process::Command::new("nslookup");
    c.args(["-type=SRV", &format!("_minecraft._tcp.{host}")]).stdin(std::process::Stdio::null()).kill_on_drop(true);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let out = tokio::time::timeout(Duration::from_secs(4), c.output()).await.ok()?.ok()?;
    parse_srv(&String::from_utf8_lossy(&out.stdout))
}

/// Ping d'un serveur : direct, puis via l'enregistrement SRV si aucun port n'est précisé
pub async fn ping(addr: &str) -> Result<Value> {
    let (host, port, explicit) = parse_addr(addr);
    if host.is_empty() {
        bail!("adresse vide");
    }
    let t = Duration::from_millis(3500);
    match slp(&host, port, t).await {
        Ok(v) => Ok(v),
        Err(e) => {
            if !explicit {
                if let Some((h, p)) = srv_lookup(&host).await {
                    return slp(&h, p, t).await;
                }
            }
            Err(e)
        }
    }
}

fn list_of(c: &crate::config::Config) -> Vec<Value> {
    c.extra.get("servers").and_then(Value::as_array).cloned().unwrap_or_default()
}

/// Liste des serveurs ; au premier appel, reprend les serveurs déjà réglés dans les instances (comme la version Python)
#[tauri::command]
pub(crate) fn srv_list(state: State<AppState>) -> Res<Vec<Value>> {
    if !state.cfg().opt_bool("servers_seeded", false) {
        state.edit(|c| {
            let mut l = list_of(c);
            for i in &c.instances {
                let a = i.server.trim();
                if !a.is_empty() && !l.iter().any(|s| s["addr"] == a) {
                    l.push(json!({"name": parse_addr(a).0, "addr": a}));
                }
            }
            c.extra.insert("servers".into(), json!(l));
            c.extra.insert("servers_seeded".into(), json!(true));
        })?;
    }
    Ok(list_of(&state.cfg()))
}

#[tauri::command]
pub(crate) fn srv_add(state: State<AppState>, addr: String) -> Res<Vec<Value>> {
    let a = addr.trim().to_lowercase();
    if !valid_addr(&a) {
        return Err("Adresse invalide.".into());
    }
    state.edit(|c| {
        let mut l = list_of(c);
        if l.iter().any(|s| s["addr"] == a.as_str()) {
            return Err("Ce serveur est déjà dans la liste.".to_string());
        }
        l.push(json!({"name": parse_addr(&a).0, "addr": a}));
        c.extra.insert("servers".into(), json!(l.clone()));
        Ok(l)
    })?
}

#[tauri::command]
pub(crate) fn srv_remove(state: State<AppState>, addr: String) -> Res<Vec<Value>> {
    state.edit(|c| {
        let mut l = list_of(c);
        l.retain(|s| s["addr"] != addr.as_str());
        c.extra.insert("servers".into(), json!(l.clone()));
        l
    })
}

/// Ping pour l'interface : jamais d'erreur, {online:false, err} si le serveur ne répond pas
#[tauri::command]
pub(crate) async fn srv_ping(addr: String) -> Value {
    match ping(&addr).await {
        Ok(v) => v,
        Err(e) => json!({"online": false, "err": e.to_string().chars().take(80).collect::<String>()}),
    }
}

/// Surveille en tâche de fond les serveurs favoris et prévient l'interface (évènement « server-online »)
/// quand l'un d'eux repasse en ligne après avoir été hors ligne.
pub fn spawn_favorite_watcher(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut was_online: HashSet<String> = HashSet::new();
        loop {
            tokio::time::sleep(Duration::from_secs(90)).await;
            let st = app.state::<crate::AppState>();
            let list = list_of(&st.cfg());
            for s in list {
                let Some(addr) = s["addr"].as_str().map(str::to_owned) else { continue };
                let now_online = ping(&addr).await.is_ok();
                let before = was_online.contains(&addr);
                if now_online && !before {
                    let _ = app.emit("server-online", json!({"name": s["name"], "addr": addr}));
                }
                if now_online { was_online.insert(addr); } else { was_online.remove(&addr); }
            }
        }
    });
}

/// Ajoute le serveur à la liste Multijoueur du jeu (servers.dat du dossier de l'instance)
#[tauri::command]
pub(crate) fn srv_to_game(state: State<AppState>, name: String, addr: String, label: String) -> Res<bool> {
    let (c, i) = state.inst(&name)?;
    let label = if label.trim().is_empty() { parse_addr(&addr).0 } else { label.trim().to_owned() };
    nbt::add_server(&c.gamedir(&i).join("servers.dat"), &label, &addr).map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_encoding() {
        assert_eq!(varint(0), [0x00]);
        assert_eq!(varint(1), [0x01]);
        assert_eq!(varint(127), [0x7f]);
        assert_eq!(varint(128), [0x80, 0x01]);
        assert_eq!(varint(255), [0xff, 0x01]);
        assert_eq!(varint(25565), [0xdd, 0xc7, 0x01]);
        assert_eq!(varint(767), [0xff, 0x05]);
        assert_eq!(varint(2_147_483_647), [0xff, 0xff, 0xff, 0xff, 0x07]);
        assert_eq!(varint(-1), [0xff, 0xff, 0xff, 0xff, 0x0f]);
        for n in [0, 1, 300, 25565, 2_097_151, i32::MAX, -1, i32::MIN] {
            let mut i = 0;
            assert_eq!(read_varint(&varint(n), &mut i).unwrap(), n);
            assert_eq!(i, varint(n).len());
        }
        assert!(read_varint(&[0x80, 0x80], &mut 0).is_err());
        assert!(read_varint(&[0xff; 6], &mut 0).is_err());
    }

    #[test]
    fn handshake_bytes() {
        // identique à la version Python : _vi(len) + 00 + _vi(767) + _vi(len(h)) + h + port + _vi(1)
        let p = handshake("localhost", 25565, 767);
        let mut want = vec![0x10, 0x00, 0xff, 0x05, 0x09];
        want.extend_from_slice(b"localhost");
        want.extend_from_slice(&[0x63, 0xdd, 0x01]);
        assert_eq!(p, want);
        assert_eq!(ping_packet(1), [0x09, 0x01, 0, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(STATUS_REQUEST, [0x01, 0x00]);
    }

    #[test]
    fn status_response() {
        let js = r#"{"version":{"name":"Paper 1.21.1","protocol":767},"players":{"max":20,"online":3,"sample":[{"name":"Steve","id":"x"}]},
            "description":{"text":"§aBienvenue ","extra":[{"text":"sur §lSolvarix"},"  !"]},"favicon":"data:image/png;base64,AAAA"}"#;
        let mut body = vec![0x00];
        body.extend(varint(js.len() as i32));
        body.extend_from_slice(js.as_bytes());
        let v = summarize(&parse_status(&body).unwrap(), 42);
        assert_eq!(v["players"], 3);
        assert_eq!(v["max"], 20);
        assert_eq!(v["version"], "Paper 1.21.1");
        assert_eq!(v["motd"], "Bienvenue sur Solvarix !");
        assert_eq!(v["icon"], "data:image/png;base64,AAAA");
        assert_eq!(v["sample"][0], "Steve");
        assert_eq!(v["ping"], 42);
        // réponse tronquée / mauvais paquet
        assert!(parse_status(&body[..body.len() - 3]).is_err());
        assert!(parse_status(&[0x01, 0x00]).is_err());
        assert_eq!(flat_text(&json!("§cRouge§r normal")), "Rouge normal");
    }

    #[test]
    fn addresses() {
        assert_eq!(parse_addr("mc.hypixel.net"), ("mc.hypixel.net".into(), 25565, false));
        assert_eq!(parse_addr(" 127.0.0.1:25566 "), ("127.0.0.1".into(), 25566, true));
        assert_eq!(parse_addr("x:abc"), ("x:abc".into(), 25565, false));
        assert!(valid_addr("mc.hypixel.net"));
        assert!(valid_addr("play.test-1.fr:25565"));
        assert!(!valid_addr("-bad.fr"));
        assert!(!valid_addr("a b.fr"));
        assert!(!valid_addr("x.fr:123456"));
        assert!(!valid_addr(""));
    }

    #[test]
    fn srv_records() {
        let win = "Serveur :   dns.local\nAddress:  192.168.1.1\n\n_minecraft._tcp.example.com\tSRV service location:\n\t  priority       = 0\n\t  weight         = 5\n\t  port           = 25577\n\t  svr hostname   = mc.example.com\n";
        assert_eq!(parse_srv(win), Some(("mc.example.com".into(), 25577)));
        let unix = "Server:\t\t127.0.0.53\n\n_minecraft._tcp.example.com\tservice = 0 5 25570 node.example.com.\n";
        assert_eq!(parse_srv(unix), Some(("node.example.com".into(), 25570)));
        assert_eq!(parse_srv("*** Can't find _minecraft._tcp.x: Non-existent domain"), None);
    }

    /// Faux serveur local : vérifie l'échange complet (handshake, status, ping)
    #[tokio::test]
    async fn ping_fake_server() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let hs = read_packet(&mut s).await.unwrap();
            assert_eq!(frame(&hs), handshake("127.0.0.1", port, PROTOCOL));
            assert_eq!(read_packet(&mut s).await.unwrap(), [0x00]);
            let js = r#"{"version":{"name":"1.21"},"players":{"max":5,"online":1},"description":"Salut"}"#;
            let mut body = vec![0x00];
            body.extend(varint(js.len() as i32));
            body.extend_from_slice(js.as_bytes());
            s.write_all(&frame(&body)).await.unwrap();
            let p = read_packet(&mut s).await.unwrap();
            s.write_all(&frame(&p)).await.unwrap();
        });
        let v = ping(&format!("127.0.0.1:{port}")).await.unwrap();
        assert_eq!(v["online"], true);
        assert_eq!(v["motd"], "Salut");
        assert_eq!(v["max"], 5);
    }
}
