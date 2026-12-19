//! HTTP + téléchargements parallèles vérifiés (c'est ici que la version Rust gagne le plus de temps).
use anyhow::{anyhow, bail, Context, Result};
use futures::stream::{self, StreamExt};
use serde::Serialize;
use sha1::{Digest, Sha1};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

use crate::config::{APP, VERSION};

const PARALLEL: usize = 32;

pub fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(format!("{APP}/{VERSION} (launcher perso)"))
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(180))
            .pool_max_idle_per_host(PARALLEL)
            .build()
            .expect("client HTTP")
    })
}

pub async fn get_json<T: serde::de::DeserializeOwned>(url: &str) -> Result<T> {
    let r = client().get(url).send().await.with_context(|| format!("GET {url}"))?;
    if !r.status().is_success() {
        bail!("{} : HTTP {}", url, r.status());
    }
    Ok(r.json().await?)
}

pub fn github_token() -> Option<String> {
    std::env::var("GITHUB_TOKEN").ok().map(|t| t.trim().to_owned()).filter(|t| !t.is_empty())
}

pub async fn get_bytes(url: &str) -> Result<Vec<u8>> {
    let mut rq = client().get(url);
    if url.starts_with("https://api.github.com/") {
        if let Some(t) = github_token() { rq = rq.bearer_auth(t).header("Accept", "application/octet-stream"); }
    }
    let r = rq.send().await.with_context(|| format!("GET {url}"))?;
    if !r.status().is_success() {
        bail!("{} : HTTP {}", url, r.status());
    }
    Ok(r.bytes().await?.to_vec())
}

/// Ko/s ; 0 = illimité. Réglé depuis Paramètres (`net::set_limit_kbps`), lu au démarrage depuis config.json.
static LIMIT_KBPS: AtomicU64 = AtomicU64::new(0);

pub fn set_limit_kbps(kbps: u64) {
    LIMIT_KBPS.store(kbps, Ordering::Relaxed);
}

/// Seau à jetons partagé entre tous les téléchargements parallèles : fait patienter si on dépasse la limite réglée.
async fn throttle(bytes: usize) {
    let kbps = LIMIT_KBPS.load(Ordering::Relaxed);
    if kbps == 0 || bytes == 0 {
        return;
    }
    static BUCKET: OnceLock<tokio::sync::Mutex<(f64, Instant)>> = OnceLock::new();
    let rate = kbps as f64 * 1024.0; // octets/s
    let bucket = BUCKET.get_or_init(|| tokio::sync::Mutex::new((rate, Instant::now())));
    loop {
        let wait = {
            let mut g = bucket.lock().await;
            let now = Instant::now();
            let elapsed = now.duration_since(g.1).as_secs_f64();
            g.1 = now;
            g.0 = (g.0 + elapsed * rate).min(rate * 2.0); // réserve de 2s max
            if g.0 >= bytes as f64 {
                g.0 -= bytes as f64;
                0.0
            } else {
                let need = (bytes as f64 - g.0) / rate;
                g.0 = 0.0;
                need
            }
        };
        if wait <= 0.0 {
            return;
        }
        tokio::time::sleep(Duration::from_secs_f64(wait.min(2.0))).await;
    }
}

pub fn sha1_hex(data: &[u8]) -> String {
    hex::encode(Sha1::digest(data))
}

pub fn sha1_file(p: &Path) -> Option<String> {
    std::fs::read(p).ok().map(|d| sha1_hex(&d))
}

/// Événements envoyés à l'interface pendant une installation / un lancement
#[derive(Clone)]
pub struct Reporter {
    /// None = sortie console (tests)
    app: Option<AppHandle>,
}

#[derive(Serialize, Clone)]
struct Progress<'a> {
    status: &'a str,
    done: usize,
    total: usize,
}

impl Reporter {
    pub fn new(app: AppHandle) -> Self { Reporter { app: Some(app) } }
    /// Sans fenêtre (serveur MCP) : sortie console.
    pub fn headless() -> Self { Reporter { app: None } }

    #[cfg(test)]
    pub fn stdout() -> Self { Reporter { app: None } }

    pub fn progress(&self, s: &str, done: usize, total: usize) {
        match &self.app {
            Some(a) => { let _ = a.emit("progress", Progress { status: s, done, total }); }
            None if total == 0 || done == total => println!("[{done}/{total}] {s}"),
            None => {}
        }
    }

    pub fn status(&self, s: &str) {
        self.progress(s, 0, 0);
    }

    pub fn log(&self, line: &str) {
        match &self.app {
            Some(a) => { let _ = a.emit("log", line); }
            None => eprintln!("{line}"),
        }
    }

    /// Émet un évènement personnalisé vers l'interface (ignoré en mode console/tests) : utilisé par l'IA pour streamer les tokens
    pub fn emit(&self, event: &str, payload: impl Serialize + Clone) {
        if let Some(a) = &self.app {
            let _ = a.emit(event, payload);
        }
    }
}

#[derive(Clone, Debug)]
pub struct Dl {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

impl Dl {
    pub fn new(url: impl Into<String>, path: PathBuf, sha1: Option<String>, size: Option<u64>) -> Self {
        Dl { url: url.into(), path, sha1, size }
    }

    /// Vérification rapide (existence + taille) : le hash n'est contrôlé qu'au téléchargement
    fn needed(&self) -> bool {
        match std::fs::metadata(&self.path) {
            Ok(m) => self.size.map_or(m.len() == 0, |s| s != m.len()),
            Err(_) => true,
        }
    }
}

async fn fetch_one(d: &Dl) -> Result<()> {
    let mut last = anyhow!("aucun essai");
    for attempt in 0..3 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(500 * attempt)).await;
        }
        match get_bytes(&d.url).await {
            Ok(data) => {
                throttle(data.len()).await;
                if let Some(h) = &d.sha1 {
                    let got = sha1_hex(&data);
                    if !got.eq_ignore_ascii_case(h) {
                        last = anyhow!("{} : somme de contrôle invalide", d.url);
                        continue;
                    }
                }
                if let Some(parent) = d.path.parent() {
                    tokio::fs::create_dir_all(parent).await?;
                }
                let tmp = d.path.with_extension(format!("part{}", uuid::Uuid::new_v4().simple()));
                tokio::fs::write(&tmp, &data).await?;
                tokio::fs::rename(&tmp, &d.path).await.or_else(|e| {
                    let _ = std::fs::remove_file(&tmp);
                    if d.path.exists() { Ok(()) } else { Err(e) }
                })?;
                return Ok(());
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Télécharge tout ce qui manque, en parallèle. Retourne le nombre de fichiers téléchargés.
pub async fn download_all(jobs: Vec<Dl>, rep: &Reporter, label: &str) -> Result<usize> {
    let mut seen = std::collections::HashSet::new();
    let todo: Vec<Dl> = jobs.into_iter().filter(|d| seen.insert(d.path.clone()) && d.needed()).collect();
    let total = todo.len();
    if total == 0 {
        return Ok(0);
    }
    let done = Arc::new(AtomicUsize::new(0));
    let step = (total / 100).max(1);
    rep.progress(label, 0, total);
    let results: Vec<Result<()>> = stream::iter(todo)
        .map(|d| {
            let (done, rep, label) = (done.clone(), rep.clone(), label.to_owned());
            async move {
                let r = fetch_one(&d).await;
                let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                if n % step == 0 || n == total {
                    rep.progress(&label, n, total);
                }
                r
            }
        })
        .buffer_unordered(PARALLEL)
        .collect()
        .await;
    let errors: Vec<String> = results.into_iter().filter_map(|r| r.err().map(|e| e.to_string())).collect();
    if !errors.is_empty() {
        bail!("{} fichier(s) n'ont pas pu être téléchargés :\n{}", errors.len(), errors.iter().take(5).cloned().collect::<Vec<_>>().join("\n"));
    }
    Ok(total)
}
