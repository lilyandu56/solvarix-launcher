//! Musique en jeu (menu Echap du mod SolvarixSync) : Spotify et Deezer.
//!
//! - Spotify : connexion OAuth (PKCE, navigateur), puis telecommande de l'appareil Spotify actif via la Web API
//!   (lecture/pause, suivant/precedent, volume, playlists). Il faut Spotify Premium et l'appli Spotify ouverte.
//! - Deezer : connexion OAuth ; Deezer ne fournit pas de lecture complete a une appli tierce, le launcher joue donc
//!   les extraits de 30 s des titres de tes playlists / favoris (evenement `music-audio` lu par music.js).
//! Le mod envoie `music <commande>` ; le launcher repond `music {json d'etat}` (voir sync.rs, `send_current`).
use anyhow::{anyhow, Result};
use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::{smtc, sync, AppState};

const PORT: u16 = 48899;
const REDIRECT: &str = "http://127.0.0.1:48899/callback";
const SP_SCOPE: &str = "user-read-playback-state user-modify-playback-state user-read-currently-playing playlist-read-private playlist-read-collaborative";

struct Mus {
    src: String,
    queue: Vec<Value>, // Deezer : titres a jouer
    idx: usize,
    playing: bool,
    pos: f64,
    dur: f64,
    vol: u32,
    playlists: Vec<Value>,
    pl_src: String,
    pl_at: i64,
    linking: bool,
}

static M: Mutex<Mus> = Mutex::new(Mus { src: String::new(), queue: Vec::new(), idx: 0, playing: false, pos: 0.0, dur: 0.0, vol: 60, playlists: Vec::new(), pl_src: String::new(), pl_at: 0, linking: false });

fn http() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| reqwest::Client::builder().user_agent("SolvarixLauncher").timeout(std::time::Duration::from_secs(15)).build().unwrap())
}

// ---------- reglages (config.extra["music"]) ----------

fn cfg(app: &AppHandle) -> Value {
    app.state::<AppState>().cfg().extra.get("music").cloned().unwrap_or(json!({}))
}

fn put(app: &AppHandle, f: impl FnOnce(&mut Value)) {
    let st = app.state::<AppState>();
    let _ = st.edit(|c| {
        let mut m = c.extra.get("music").cloned().unwrap_or(json!({}));
        f(&mut m);
        c.extra.insert("music".into(), m);
    });
}

fn s(v: &Value) -> &str { v.as_str().unwrap_or("") }

fn linked(m: &Value, svc: &str) -> bool {
    if svc == "spotify" { !s(&m["sp"]["refresh"]).is_empty() } else { !s(&m["dz"]["access"]).is_empty() }
}

fn active_src(m: &Value) -> String {
    let cur = M.lock().unwrap().src.clone();
    let pick = if !cur.is_empty() { cur } else { s(&m["src"]).to_owned() };
    if pick == "spotify" || pick == "deezer" { return pick; }
    if linked(m, "spotify") { "spotify".into() } else if linked(m, "deezer") { "deezer".into() } else { "spotify".into() }
}

// ---------- Spotify ----------

async fn sp_token(app: &AppHandle) -> Result<String> {
    let m = cfg(app);
    let now = chrono::Utc::now().timestamp();
    if !s(&m["sp"]["access"]).is_empty() && m["sp"]["exp"].as_i64().unwrap_or(0) > now + 30 {
        return Ok(s(&m["sp"]["access"]).to_owned());
    }
    let refresh = s(&m["sp"]["refresh"]);
    if refresh.is_empty() { return Err(anyhow!("Spotify n'est pas connecté.")); }
    let r: Value = http().post("https://accounts.spotify.com/api/token")
        .form(&[("grant_type", "refresh_token"), ("refresh_token", refresh), ("client_id", s(&m["spotify_client_id"]))])
        .send().await?.json().await?;
    let a = r["access_token"].as_str().ok_or_else(|| anyhow!("Connexion Spotify expirée : reconnecte-toi."))?.to_owned();
    let exp = now + r["expires_in"].as_i64().unwrap_or(3600);
    let nr = r["refresh_token"].as_str().map(str::to_owned);
    let a2 = a.clone();
    put(app, move |m| { m["sp"]["access"] = json!(a2); m["sp"]["exp"] = json!(exp); if let Some(nr) = nr { m["sp"]["refresh"] = json!(nr); } });
    Ok(a)
}

async fn sp_api(app: &AppHandle, method: reqwest::Method, path: &str, body: Option<Value>) -> Result<Value> {
    let tok = sp_token(app).await?;
    let mut rq = http().request(method, format!("https://api.spotify.com/v1{path}")).bearer_auth(tok);
    if let Some(b) = body { rq = rq.json(&b); }
    let r = rq.send().await?;
    let code = r.status().as_u16();
    if code == 204 || code == 202 { return Ok(Value::Null); }
    let txt = r.text().await?;
    let v: Value = serde_json::from_str(&txt).unwrap_or(Value::Null);
    if code >= 400 {
        let msg = match v["error"]["reason"].as_str() {
            Some("NO_ACTIVE_DEVICE") => "Aucun lecteur Spotify actif : ouvre Spotify sur ton PC.".to_owned(),
            Some("PREMIUM_REQUIRED") => "Spotify Premium est nécessaire pour la télécommande.".to_owned(),
            _ => v["error"]["message"].as_str().unwrap_or(&txt).to_owned(),
        };
        return Err(anyhow!(msg));
    }
    Ok(v)
}

async fn sp_wake(app: &AppHandle) -> Result<()> {
    let mut d = sp_api(app, reqwest::Method::GET, "/me/player/devices", None).await?;
    if d["devices"][0]["id"].as_str().is_none() {
        // Aucun lecteur ouvert : on ouvre le lecteur web Spotify dans le navigateur par defaut et on attend qu'il apparaisse.
        let _ = open::that("https://open.spotify.com/");
        for _ in 0..15 {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            d = sp_api(app, reqwest::Method::GET, "/me/player/devices", None).await?;
            if d["devices"][0]["id"].as_str().is_some() { break; }
        }
    }
    let id = d["devices"][0]["id"].as_str().ok_or_else(|| anyhow!("Aucun lecteur Spotify : le lecteur web s'est ouvert dans ton navigateur, clique sur lecture une fois puis reessaie."))?.to_owned();
    sp_api(app, reqwest::Method::PUT, "/me/player", Some(json!({"device_ids": [id], "play": true}))).await?;
    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    Ok(())
}

async fn sp_cmd(app: &AppHandle, cmd: &str, arg: &str) -> Result<()> {
    use reqwest::Method as H;
    match cmd {
        "toggle" => {
            let st = sp_api(app, H::GET, "/me/player", None).await?;
            if st.is_null() { return sp_wake(app).await; }
            let p = if st["is_playing"].as_bool() == Some(true) { "pause" } else { "play" };
            sp_api(app, H::PUT, &format!("/me/player/{p}"), None).await?;
        }
        "next" => { sp_api(app, H::POST, "/me/player/next", None).await?; }
        "prev" => { sp_api(app, H::POST, "/me/player/previous", None).await?; }
        "vol" => { let n: u32 = arg.trim().parse().unwrap_or(50).min(100); sp_api(app, H::PUT, &format!("/me/player/volume?volume_percent={n}"), None).await?; }
        "playlist" => {
            if sp_api(app, H::GET, "/me/player", None).await?.is_null() { sp_wake(app).await?; }
            sp_api(app, H::PUT, "/me/player/play", Some(json!({"context_uri": format!("spotify:playlist:{}", arg.trim())}))).await?;
        }
        _ => {}
    }
    Ok(())
}

async fn sp_state(app: &AppHandle) -> Value {
    match sp_api(app, reqwest::Method::GET, "/me/player", None).await {
        Ok(Value::Null) => json!({"msg": "Aucun lecteur Spotify actif : ouvre Spotify sur ton PC."}),
        Ok(v) => {
            let it = &v["item"];
            let artists: Vec<&str> = it["artists"].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str()).collect()).unwrap_or_default();
            json!({"title": s(&it["name"]), "artist": artists.join(", "), "album": s(&it["album"]["name"]), "cover": s(&it["album"]["images"].get(1).unwrap_or(&it["album"]["images"][0])["url"]),
                   "playing": v["is_playing"].as_bool().unwrap_or(false), "pos": v["progress_ms"].as_i64().unwrap_or(0) / 1000,
                   "dur": it["duration_ms"].as_i64().unwrap_or(0) / 1000, "vol": v["device"]["volume_percent"].as_i64().unwrap_or(50), "device": s(&v["device"]["name"])})
        }
        Err(e) => json!({"msg": e.to_string()}),
    }
}

async fn sp_playlists(app: &AppHandle) -> Result<Vec<Value>> {
    let v = sp_api(app, reqwest::Method::GET, "/me/playlists?limit=30", None).await?;
    Ok(v["items"].as_array().map(|a| a.iter().filter(|p| p["id"].is_string()).map(|p| json!({"id": p["id"], "name": p["name"]})).collect()).unwrap_or_default())
}

// ---------- Deezer ----------

async fn dz_get(app: &AppHandle, path: &str) -> Result<Value> {
    let m = cfg(app);
    let t = s(&m["dz"]["access"]);
    if t.is_empty() { return Err(anyhow!("Deezer n'est pas connecté.")); }
    let sep = if path.contains('?') { '&' } else { '?' };
    let v: Value = http().get(format!("https://api.deezer.com{path}{sep}access_token={t}")).send().await?.json().await?;
    if v.get("error").is_some() { return Err(anyhow!("Deezer : {}", v["error"]["message"].as_str().unwrap_or("erreur"))); }
    Ok(v)
}

async fn dz_playlists(app: &AppHandle) -> Result<Vec<Value>> {
    let v = dz_get(app, "/user/me/playlists?limit=30").await?;
    let mut out = vec![json!({"id": "fav", "name": "Titres favoris"})];
    if let Some(a) = v["data"].as_array() { for p in a { out.push(json!({"id": p["id"].to_string(), "name": p["title"]})); } }
    Ok(out)
}

fn dz_play_current(app: &AppHandle) {
    let (url, vol) = {
        let m = M.lock().unwrap();
        (m.queue.get(m.idx).map(|t| s(&t["preview"]).to_owned()).unwrap_or_default(), m.vol)
    };
    if url.is_empty() { return; }
    let _ = app.emit("music-audio", json!({"cmd": "play", "url": url, "vol": vol}));
}

async fn dz_cmd(app: &AppHandle, cmd: &str, arg: &str) -> Result<()> {
    match cmd {
        "playlist" => {
            let id = arg.trim();
            let v = if id == "fav" { dz_get(app, "/user/me/tracks?limit=100").await? } else { dz_get(app, &format!("/playlist/{id}/tracks?limit=100")).await? };
            let q: Vec<Value> = v["data"].as_array().map(|a| a.iter().filter(|t| !s(&t["preview"]).is_empty()).cloned().collect()).unwrap_or_default();
            if q.is_empty() { return Err(anyhow!("Cette playlist n'a aucun extrait lisible.")); }
            { let mut m = M.lock().unwrap(); m.queue = q; m.idx = 0; m.playing = true; m.pos = 0.0; }
            dz_play_current(app);
        }
        "toggle" => {
            let (empty, now) = { let mut m = M.lock().unwrap(); m.playing = !m.playing; (m.queue.is_empty(), m.playing) };
            if empty { M.lock().unwrap().playing = false; return Err(anyhow!("Choisis d'abord une playlist.")); }
            let _ = app.emit("music-audio", json!({"cmd": if now { "resume" } else { "pause" }}));
        }
        "next" | "prev" => {
            { let mut m = M.lock().unwrap(); let n = m.queue.len(); if n == 0 { return Ok(()); } m.idx = if cmd == "next" { (m.idx + 1) % n } else { (m.idx + n - 1) % n }; m.playing = true; m.pos = 0.0; }
            dz_play_current(app);
        }
        "vol" => {
            let n: u32 = arg.trim().parse().unwrap_or(60).min(100);
            M.lock().unwrap().vol = n;
            let _ = app.emit("music-audio", json!({"cmd": "vol", "vol": n}));
        }
        _ => {}
    }
    Ok(())
}

fn dz_state() -> Value {
    let m = M.lock().unwrap();
    match m.queue.get(m.idx) {
        Some(t) => json!({"title": s(&t["title"]), "artist": s(&t["artist"]["name"]), "album": s(&t["album"]["title"]), "cover": s(&t["album"]["cover_medium"]), "playing": m.playing,
                          "pos": m.pos as i64, "dur": m.dur as i64, "vol": m.vol, "device": "Launcher (extraits 30 s)"}),
        None => json!({"msg": "Choisis une playlist : le launcher joue les extraits de 30 s.", "vol": m.vol}),
    }
}

// ---------- pochette de la session multimedia Windows : ecrite dans un fichier temporaire, lue par le mod via file:/// ----------

static COVER: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));

async fn smtc_cover(key: &str) -> String {
    { let g = COVER.lock().unwrap(); if g.0 == key { return g.1.clone(); } }
    let bytes = tokio::task::spawn_blocking(smtc::cover).await.ok().flatten();
    let url = match bytes {
        Some(b) => {
            let name = format!("solvarix-cover-{}.img", &hex::encode(Sha256::digest(key.as_bytes()))[..12]);
            let p = std::env::temp_dir().join(name);
            if std::fs::write(&p, b).is_ok() { format!("file:///{}", p.display().to_string().replace('\\', "/")) } else { String::new() }
        }
        None => String::new(),
    };
    let old = { let mut g = COVER.lock().unwrap(); let o = g.1.clone(); *g = (key.to_owned(), url.clone()); o };
    if let Some(f) = old.strip_prefix("file:///") { if old != url { let _ = std::fs::remove_file(f); } }
    url
}

// ---------- site d'ou vient le son ----------

/// (nom affiche, domaine pour le logo, mots reperes dans le titre de la fenetre). Les plus precis d'abord.
const SITES: &[(&str, &str, &[&str])] = &[
    ("YouTube Music", "music.youtube.com", &["youtube music"]),
    ("YouTube", "youtube.com", &["- youtube", "youtube"]),
    ("Spotify", "spotify.com", &["spotify"]),
    ("Deezer", "deezer.com", &["deezer"]),
    ("SoundCloud", "soundcloud.com", &["soundcloud"]),
    ("Apple Music", "music.apple.com", &["apple music"]),
    ("Twitch", "twitch.tv", &["twitch"]),
    ("Netflix", "netflix.com", &["netflix"]),
    ("Prime Video", "primevideo.com", &["prime video"]),
    ("Disney+", "disneyplus.com", &["disney+"]),
    ("Crunchyroll", "crunchyroll.com", &["crunchyroll"]),
    ("Anime-Sama", "anime-sama.tv", &["anime-sama", "anime sama"]),
    ("TikTok", "tiktok.com", &["tiktok"]),
    ("Dailymotion", "dailymotion.com", &["dailymotion"]),
    ("Bandcamp", "bandcamp.com", &["bandcamp"]),
    ("Tidal", "tidal.com", &["tidal"]),
];

fn site_of(text: &str) -> Option<(&'static str, &'static str)> {
    let t = text.to_lowercase();
    SITES.iter().find(|(_, _, keys)| keys.iter().any(|k| t.contains(k))).map(|(n, d, _)| (*n, *d))
}

/// Reconnait d'ou vient le son : appli native d'abord, puis fenetre de navigateur dont le titre contient le titre joue, puis n'importe quelle fenetre de site connu.
fn detect_site(app: &str, title: &str) -> Option<(&'static str, &'static str)> {
    if let Some(s) = site_of(app) { return Some(s); }
    let titles = smtc::window_titles();
    let key: String = title.to_lowercase().chars().take(24).collect();
    if key.trim().len() >= 3 {
        if let Some(s) = titles.iter().filter(|w| w.to_lowercase().contains(&key)).find_map(|w| site_of(w)) { return Some(s); }
    }
    titles.iter().find_map(|w| site_of(w))
}

fn logo_url(domain: &str) -> String { format!("https://www.google.com/s2/favicons?domain={domain}&sz=64") }
// ---------- etat envoye au mod ----------

async fn build_state(app: &AppHandle, err: Option<String>) -> Value {
    // 1) Session multimedia Windows (site Spotify / Deezer ouvert dans le navigateur, ou appli) : gratuit, sans identifiants.
    if let Some(n) = tokio::task::spawn_blocking(smtc::now).await.ok().flatten() {
        let cover = smtc_cover(&format!("{}|{}", n.title, n.artist)).await;
        let found = tokio::task::spawn_blocking({ let (a, t) = (n.app.clone(), n.title.clone()); move || detect_site(&a, &t) }).await.ok().flatten();
        let src = if found.map(|f| f.0) == Some("Deezer") || n.app.to_lowercase().contains("deezer") { "deezer" } else { "spotify" };
        let (site, logo) = found.map(|(a, d)| (a.to_owned(), logo_url(d))).unwrap_or_default();
        let mut st = json!({"title": n.title, "artist": n.artist, "album": n.album, "cover": cover, "playing": n.playing, "pos": n.pos, "dur": n.dur,
                            "device": n.app, "src": src, "site": site, "logo": logo, "mode": "smtc", "live": true, "linking": false,
                            "spotify": {"linked": true, "configured": true}, "deezer": {"linked": true, "configured": true}});
        if let Some(e) = err { st["msg"] = json!(e); }
        return st;
    }
    // 2) Sinon : API Spotify / Deezer si le compte developpeur a ete renseigne (reglage avance).
    let m = cfg(app);
    let src = active_src(&m);
    let mut st = if !linked(&m, &src) { json!({}) } else if src == "spotify" { sp_state(app).await } else { dz_state() };
    if linked(&m, &src) {
        let now = chrono::Utc::now().timestamp();
        let stale = { let g = M.lock().unwrap(); g.pl_src != src || g.playlists.is_empty() || now - g.pl_at > 120 };
        if stale {
            let r = if src == "spotify" { sp_playlists(app).await } else { dz_playlists(app).await };
            if let Ok(p) = r { let mut g = M.lock().unwrap(); g.playlists = p; g.pl_src = src.clone(); g.pl_at = now; }
        }
        st["playlists"] = Value::Array(M.lock().unwrap().playlists.clone());
    }
    st["src"] = json!(src);
    st["site"] = json!(if src == "deezer" { "Deezer" } else { "Spotify" });
    st["logo"] = json!(logo_url(if src == "deezer" { "deezer.com" } else { "spotify.com" }));
    st["spotify"] = json!({"linked": linked(&m, "spotify"), "configured": !s(&m["spotify_client_id"]).is_empty()});
    st["deezer"] = json!({"linked": linked(&m, "deezer"), "configured": !s(&m["deezer_app_id"]).is_empty() && !s(&m["deezer_secret"]).is_empty()});
    st["linking"] = json!(M.lock().unwrap().linking);
    st["live"] = json!(linked(&m, &src));
    if let Some(e) = err { st["msg"] = json!(e); }
    st
}

async fn push_state(app: &AppHandle, err: Option<String>) {
    let st = build_state(app, err).await;
    sync::send_current(&format!("music {st}"));
}

/// Au lancement du jeu : si Spotify/Deezer est configure mais pas encore connecte, ouvre la page de connexion dans le navigateur par defaut
/// (une fois par session). La connexion est detectee automatiquement quand la page de retour est atteinte.
pub fn auto_link(app: &AppHandle) {
    static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let m = cfg(app);
    if linked(&m, "spotify") || linked(&m, "deezer") || ASKED.swap(true, std::sync::atomic::Ordering::SeqCst) { return; }
    let sp = !s(&m["spotify_client_id"]).is_empty();
    let dz = !s(&m["deezer_app_id"]).is_empty() && !s(&m["deezer_secret"]).is_empty();
    let svc = match (sp, dz, s(&m["src"])) { (_, true, "deezer") => "deezer", (true, _, _) => "spotify", (false, true, _) => "deezer", _ => return };
    let (app, svc) = (app.clone(), svc.to_owned());
    tauri::async_runtime::spawn(async move {
        if tokio::task::spawn_blocking(smtc::now).await.ok().flatten().is_some() { return; }
        let _ = link(&app, &svc).await;
    });
}

/// Ligne `music ...` recue du mod (en jeu).
pub fn handle_line(app: &AppHandle, line: &str) {
    let Some(rest) = line.strip_prefix("music ") else { return };
    let (app, rest) = (app.clone(), rest.trim().to_owned());
    tauri::async_runtime::spawn(async move {
        let (cmd, arg) = rest.split_once(' ').unwrap_or((rest.as_str(), ""));
        let m = cfg(&app);
        let mut err: Option<String> = None;
        let session = tokio::task::spawn_blocking(smtc::now).await.ok().flatten().is_some();
        match cmd {
            "state" => {}
            "open" => { let _ = open::that(if arg == "deezer" { "https://www.deezer.com/" } else { "https://open.spotify.com/" }); }
            "toggle" | "next" | "prev" | "vol" | "playlist" if session => {
                if matches!(cmd, "toggle" | "next" | "prev") {
                    let before = tokio::task::spawn_blocking(smtc::now).await.ok().flatten();
                    let c = cmd.to_owned(); let _ = tokio::task::spawn_blocking(move || smtc::control(&c)).await;
                    // On attend que Windows publie le nouvel etat (lecture/pause, ou nouveau titre) au lieu d'un delai fixe :
                    // sinon on renvoie l'ancien etat au jeu, qui se « resynchronise » seul 2 s plus tard.
                    for _ in 0..14 {
                        tokio::time::sleep(std::time::Duration::from_millis(120)).await;
                        let cur = tokio::task::spawn_blocking(smtc::now).await.ok().flatten();
                        let changed = match (&before, &cur) {
                            (Some(b), Some(n)) => if cmd == "toggle" { b.playing != n.playing } else { b.title != n.title || b.artist != n.artist },
                            _ => true,
                        };
                        if changed { break; }
                    }
                } else {
                    tokio::time::sleep(std::time::Duration::from_millis(450)).await;
                }
            }
            "src" => { if arg == "spotify" || arg == "deezer" { M.lock().unwrap().src = arg.to_owned(); put(&app, |m| m["src"] = json!(arg)); M.lock().unwrap().playlists.clear(); } }
            "link" => { if let Err(e) = link(&app, arg).await { err = Some(e.to_string()); } }
            "toggle" | "next" | "prev" | "vol" | "playlist" => {
                let src = active_src(&m);
                let r = if !linked(&m, &src) { Err(anyhow!("Connecte-toi d'abord.")) } else if src == "spotify" { sp_cmd(&app, cmd, arg).await } else { dz_cmd(&app, cmd, arg).await };
                if let Err(e) = r { err = Some(e.to_string()); }
                tokio::time::sleep(std::time::Duration::from_millis(450)).await;
            }
            _ => {}
        }
        push_state(&app, err).await;
    });
}

// ---------- connexion OAuth (navigateur) ----------

fn b64url(b: &[u8]) -> String { base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b) }

fn query_param(req: &str, key: &str) -> Option<String> {
    let line = req.lines().next()?;
    let q = line.split_whitespace().nth(1)?.split_once('?')?.1;
    q.split('&').find_map(|kv| kv.split_once('=').filter(|(k, _)| *k == key).map(|(_, v)| v.to_owned()))
}

async fn link(app: &AppHandle, svc: &str) -> Result<()> {
    let m = cfg(app);
    let state = format!("{svc}-{}", uuid::Uuid::new_v4().simple());
    let verifier = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
    let url = match svc {
        "spotify" => {
            let cid = s(&m["spotify_client_id"]);
            if cid.is_empty() { return Err(anyhow!("Renseigne l'ID client Spotify (Paramètres > Musique).")); }
            let challenge = b64url(&Sha256::digest(verifier.as_bytes()));
            format!("https://accounts.spotify.com/authorize?client_id={cid}&response_type=code&redirect_uri={}&code_challenge_method=S256&code_challenge={challenge}&scope={}&state={state}",
                    enc(REDIRECT), enc(SP_SCOPE))
        }
        "deezer" => {
            let id = s(&m["deezer_app_id"]);
            if id.is_empty() || s(&m["deezer_secret"]).is_empty() { return Err(anyhow!("Renseigne l'ID et la clé secrète Deezer (Paramètres > Musique).")); }
            format!("https://connect.deezer.com/oauth/auth.php?app_id={id}&redirect_uri={}&perms=basic_access,offline_access&state={state}", enc(REDIRECT))
        }
        _ => return Err(anyhow!("Service inconnu.")),
    };
    {
        let mut g = M.lock().unwrap();
        if g.linking { return Err(anyhow!("Une connexion est déjà en cours.")); }
        g.linking = true;
    }
    let l = match TcpListener::bind(("127.0.0.1", PORT)).await {
        Ok(l) => l,
        Err(e) => { M.lock().unwrap().linking = false; return Err(anyhow!("Port {PORT} occupé : {e}")); }
    };
    let (app2, svc2) = (app.clone(), svc.to_owned());
    tauri::async_runtime::spawn(async move {
        let res = wait_callback(&app2, l, &svc2, &state, &verifier).await;
        M.lock().unwrap().linking = false;
        let _ = app2.emit("music-link", json!({"service": svc2, "ok": res.is_ok(), "error": res.as_ref().err().map(|e| e.to_string())}));
        M.lock().unwrap().playlists.clear();
        push_state(&app2, res.err().map(|e| e.to_string())).await;
    });
    let _ = open::that(url);
    Ok(())
}

fn enc(v: &str) -> String {
    v.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

async fn wait_callback(app: &AppHandle, l: TcpListener, svc: &str, state: &str, verifier: &str) -> Result<()> {
    let fut = async {
        loop {
            let (mut sock, _) = l.accept().await?;
            let mut buf = vec![0u8; 8192];
            let n = sock.read(&mut buf).await?;
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let page = |t: &str| format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n<!doctype html><meta charset=utf-8><body style=\"font-family:sans-serif;background:#0d0d12;color:#fff;text-align:center;padding-top:20vh\"><h2>{t}</h2><p>Tu peux fermer cet onglet.</p>");
            let (Some(code), Some(st)) = (query_param(&req, "code"), query_param(&req, "state")) else {
                let denied = query_param(&req, "error").is_some() || query_param(&req, "error_reason").is_some();
                let _ = sock.write_all(page(if denied { "Connexion refusée" } else { "En attente..." }).as_bytes()).await;
                if denied { return Err::<(), anyhow::Error>(anyhow!("Connexion refusée.")); }
                continue;
            };
            if st != state { let _ = sock.write_all(page("Demande invalide").as_bytes()).await; continue; }
            let r = exchange(app, svc, &code, verifier).await;
            let _ = sock.write_all(page(if r.is_ok() { "Solvarix est connecté" } else { "Échec de la connexion" }).as_bytes()).await;
            return r;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(240), fut).await.map_err(|_| anyhow!("Connexion expirée."))?
}

async fn exchange(app: &AppHandle, svc: &str, code: &str, verifier: &str) -> Result<()> {
    let m = cfg(app);
    if svc == "spotify" {
        let r: Value = http().post("https://accounts.spotify.com/api/token")
            .form(&[("grant_type", "authorization_code"), ("code", code), ("redirect_uri", REDIRECT), ("client_id", s(&m["spotify_client_id"])), ("code_verifier", verifier)])
            .send().await?.json().await?;
        let a = r["access_token"].as_str().ok_or_else(|| anyhow!("Spotify : {}", r["error_description"].as_str().unwrap_or("jeton refusé")))?.to_owned();
        let rf = r["refresh_token"].as_str().unwrap_or("").to_owned();
        let exp = chrono::Utc::now().timestamp() + r["expires_in"].as_i64().unwrap_or(3600);
        put(app, move |m| { m["sp"] = json!({"access": a, "refresh": rf, "exp": exp}); });
    } else {
        let r: Value = http().get("https://connect.deezer.com/oauth/access_token.php")
            .query(&[("app_id", s(&m["deezer_app_id"])), ("secret", s(&m["deezer_secret"])), ("code", code), ("output", "json")])
            .send().await?.json().await?;
        let a = r["access_token"].as_str().ok_or_else(|| anyhow!("Deezer : jeton refusé (vérifie l'ID et la clé secrète)."))?.to_owned();
        put(app, move |m| { m["dz"] = json!({"access": a}); });
    }
    Ok(())
}

// ---------- commandes pour l'interface du launcher ----------

#[tauri::command]
pub fn music_status(app: AppHandle) -> Value {
    let m = cfg(&app);
    json!({"spotify_client_id": s(&m["spotify_client_id"]), "deezer_app_id": s(&m["deezer_app_id"]), "deezer_secret": !s(&m["deezer_secret"]).is_empty(),
           "spotify": linked(&m, "spotify"), "deezer": linked(&m, "deezer"), "redirect": REDIRECT})
}

#[tauri::command]
pub fn music_save_ids(app: AppHandle, spotify_client_id: String, deezer_app_id: String, deezer_secret: String) {
    put(&app, move |m| {
        m["spotify_client_id"] = json!(spotify_client_id.trim());
        m["deezer_app_id"] = json!(deezer_app_id.trim());
        if !deezer_secret.trim().is_empty() { m["deezer_secret"] = json!(deezer_secret.trim()); }
    });
}

#[tauri::command]
pub async fn music_link(app: AppHandle, service: String) -> Result<(), String> {
    link(&app, &service).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub fn music_unlink(app: AppHandle, service: String) {
    put(&app, |m| { if service == "spotify" { m["sp"] = json!({}); } else { m["dz"] = json!({}); } });
    M.lock().unwrap().playlists.clear();
    if service == "deezer" { let _ = app.emit("music-audio", json!({"cmd": "pause"})); }
}

#[tauri::command]
pub fn music_audio_tick(pos: f64, dur: f64) {
    let mut m = M.lock().unwrap();
    m.pos = pos;
    if dur.is_finite() { m.dur = dur; }
}

#[tauri::command]
pub fn music_audio_ended(app: AppHandle) {
    let n = { let mut m = M.lock().unwrap(); let n = m.queue.len(); if n == 0 { return; } m.idx = (m.idx + 1) % n; m.pos = 0.0; n };
    if n > 0 { dz_play_current(&app); }
}
