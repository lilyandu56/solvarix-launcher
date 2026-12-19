//! SolvarixSync : mod compagnon installé dans les instances + serveur socket local (port de solvarix_sync.py).
//!
//! - `ensure` copie le bon jar embarqué (sync/*.jar, régénérés par sync/build_sync.ps1) dans les mods de l'instance.
//! - `Server` : le mod se connecte à 127.0.0.1 (propriété JVM `solvarix.sync.port`) ; le launcher lui envoie
//!   `msg ...` (message dans le chat) / `reload` (recharge des ressources), le mod renvoie `hello` / `ready N` / `bye`.
use anyhow::Result;
use std::path::Path;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

const UNIVERSAL: &[u8] = include_bytes!("../sync/solvarixsync-universal.jar");
// Vestiaire de skins en jeu : un jar par version de Minecraft (26.x), compile depuis le meme code (sync/skins, versions.json).
const FABRIC_26_1: &[u8] = include_bytes!("../sync/solvarixsync-fabric-26.1.jar");
const FABRIC_26_2: &[u8] = include_bytes!("../sync/solvarixsync-fabric-26.2.jar");
const FABRIC_26_3: &[u8] = include_bytes!("../sync/solvarixsync-fabric-26.3.jar");
const FABRIC_26_4: &[u8] = include_bytes!("../sync/solvarixsync-fabric-26.4.jar");
const FORGE_OLD: &[u8] = include_bytes!("../sync/solvarixsync-forge-old.jar");
const FORGE: &[u8] = include_bytes!("../sync/solvarixsync-forge.jar");
const NEOFORGE_26_1: &[u8] = include_bytes!("../sync/solvarixsync-neoforge-26.1.jar");
const NEOFORGE_26_2: &[u8] = include_bytes!("../sync/solvarixsync-neoforge-26.2.jar");
const NEOFORGE_26_3: &[u8] = include_bytes!("../sync/solvarixsync-neoforge-26.3.jar");
const NEOFORGE_26_4: &[u8] = include_bytes!("../sync/solvarixsync-neoforge-26.4.jar");
const NEOFORGE: &[u8] = include_bytes!("../sync/solvarixsync-neoforge.jar");

const JAR_NAME: &str = "solvarixsync.jar";

/// "1.12.2" -> (1, 12, 2)
fn parse(v: &str) -> (u32, u32, u32) {
    let mut it = v.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(|s| s.parse::<u32>().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

/// Jar à installer pour ce loader / cette version de Minecraft (None = non pris en charge).
pub fn jar_for(loader: &str, mc_version: &str) -> Option<&'static [u8]> {
    let mc = parse(mc_version);
    let loader = if loader == "solvarix" { "fabric" } else { loader }; // le loader Solvarix repose sur Fabric
    match loader {
        // vestiaire de skins en jeu (SolvarixSync 26.x) : une version de Minecraft pas encore compilee (ex. 26.4) retombe sur le jar generique
        "fabric" | "quilt" if (mc.0, mc.1) == (26, 1) => Some(FABRIC_26_1),
        "fabric" | "quilt" if (mc.0, mc.1) == (26, 2) => Some(FABRIC_26_2),
        "fabric" | "quilt" if (mc.0, mc.1) == (26, 3) => Some(FABRIC_26_3),
        "fabric" | "quilt" if (mc.0, mc.1) == (26, 4) => Some(FABRIC_26_4),
        "fabric" | "quilt" | "legacyfabric" => Some(UNIVERSAL),
        "forge" => Some(if mc < (1, 13, 0) { FORGE_OLD } else { FORGE }),
        "neoforge" if (mc.0, mc.1) == (26, 1) => Some(NEOFORGE_26_1),
        "neoforge" if (mc.0, mc.1) == (26, 2) => Some(NEOFORGE_26_2),
        "neoforge" if (mc.0, mc.1) == (26, 3) => Some(NEOFORGE_26_3),
        "neoforge" if (mc.0, mc.1) == (26, 4) => Some(NEOFORGE_26_4),
        "neoforge" => Some(if mc < (1, 20, 2) { FORGE } else { NEOFORGE }),
        _ => None,
    }
}

/// Installe SolvarixSync dans le dossier de mods. Retourne true si le mod est en place.
pub fn ensure(loader: &str, mc_version: &str, mods_dir: &Path) -> Result<bool> {
    let Some(jar) = jar_for(loader, mc_version) else { return Ok(false) };
    std::fs::create_dir_all(mods_dir)?;
    let _ = std::fs::remove_file(mods_dir.join("solarsync.jar")); // ancien module (ancien nom)
    let dst = mods_dir.join(JAR_NAME);
    if std::fs::metadata(&dst).map(|m| m.len() as usize).ok() != Some(jar.len()) {
        std::fs::write(&dst, jar)?;
    }
    Ok(true)
}

/// Retire SolvarixSync d'un dossier de mods : le mod ne fonctionne qu'avec ce launcher, il ne doit donc être
/// présent que pendant une partie lancée depuis Solvarix (sinon les autres launchers affichent une erreur).
pub fn remove(mods_dir: &Path) {
    for n in [JAR_NAME, "solarsync.jar"] {
        let _ = std::fs::remove_file(mods_dir.join(n));
    }
}

/// Nettoyage au démarrage : retire le mod du dossier partagé et des dossiers d'instance (reste d'une partie interrompue).
pub fn cleanup_all(cfg: &crate::config::Config) {
    remove(&crate::config::mc_dir().join("mods"));
    for i in &cfg.instances {
        remove(&crate::content::instance_mods_dir(cfg, i));
        remove(&cfg.gamedir(i).join("mods"));
    }
}

/// Canal d'envoi vers le mod de la partie en cours (None = pas de jeu connecte) : permet au launcher de pousser skin / cape / musique en direct.
static CURRENT: std::sync::Mutex<Option<mpsc::UnboundedSender<String>>> = std::sync::Mutex::new(None);

/// Envoie une ligne au mod de la partie en cours (ignoree si aucune partie).
pub fn send_current(line: &str) {
    if let Some(tx) = CURRENT.lock().unwrap().as_ref() { let _ = tx.send(line.to_owned()); }
}

pub struct Server {
    pub port: u16,
    tx: mpsc::UnboundedSender<String>,
    task: tokio::task::JoinHandle<()>,
}

impl Server {
    /// Écoute sur 127.0.0.1 (port libre) ; `on_line` reçoit chaque ligne envoyée par le mod.
    /// Les connexions successives sont acceptées (utile si le jeu est relancé après un plantage).
    pub async fn start(on_line: impl Fn(String) + Send + 'static) -> Result<Self> {
        Self::start_with(Vec::new(), on_line).await
    }

    /// Comme `start`, mais envoie `hello` (lignes de configuration) au mod à chaque nouvelle connexion.
    pub async fn start_with(hello: Vec<String>, on_line: impl Fn(String) + Send + 'static) -> Result<Self> {
        let l = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = l.local_addr()?.port();
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        *CURRENT.lock().unwrap() = Some(tx.clone());
        let task = tokio::spawn(async move {
            while let Ok((s, _)) = l.accept().await {
                let (r, mut w) = s.into_split();
                for h in &hello {
                    if w.write_all(format!("{}\n", h.replace('\n', " ")).as_bytes()).await.is_err() { break; }
                }
                let mut lines = BufReader::new(r).lines();
                loop {
                    tokio::select! {
                        l = lines.next_line() => match l {
                            Ok(Some(l)) => on_line(l.trim().to_owned()),
                            _ => break,
                        },
                        m = rx.recv() => match m {
                            Some(m) => { if w.write_all(format!("{}\n", m.replace('\n', " ")).as_bytes()).await.is_err() { break; } }
                            None => return,
                        },
                    }
                }
            }
        });
        Ok(Server { port, tx, task })
    }

    /// Envoie une commande au mod (ignorée si le jeu n'est pas connecté).
    pub fn send(&self, line: &str) {
        let _ = self.tx.send(line.to_owned());
    }

    pub fn close(&self) {
        *CURRENT.lock().unwrap() = None;
        self.task.abort();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        *CURRENT.lock().unwrap() = None;
        self.task.abort();
    }
}

/// Texte d'état affiché quand le mod signale « hello » / « ready N » (comme `_sync_line` de launcher.py).
pub fn status_for(line: &str) -> Option<String> {
    if !(line.starts_with("ready") || line.starts_with("hello")) {
        return None;
    }
    let n = line.rsplit(' ').next().unwrap_or("");
    let mods = if line.contains(' ') && n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty() { format!(" – {n} mods") } else { String::new() };
    Some(format!("Minecraft prêt{mods} (SolvarixSync)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jar_selection() {
        assert!(jar_for("vanilla", "1.21").is_none());
        // 26.1, 26.2 et 26.3 : jar dedie ; une version 26.x non compilee retombe sur le jar generique
        assert_eq!(jar_for("fabric", "26.1.2").unwrap().len(), FABRIC_26_1.len());
        assert_eq!(jar_for("fabric", "26.2").unwrap().len(), FABRIC_26_2.len());
        assert_eq!(jar_for("quilt", "26.3").unwrap().len(), FABRIC_26_3.len());
        assert_eq!(jar_for("fabric", "26.4").unwrap().len(), FABRIC_26_4.len());
        assert_eq!(jar_for("neoforge", "26.3").unwrap().len(), NEOFORGE_26_3.len());
        assert_eq!(jar_for("neoforge", "26.4").unwrap().len(), NEOFORGE_26_4.len());
        assert_eq!(jar_for("forge", "1.12.2").unwrap().len(), FORGE_OLD.len());
        assert_eq!(jar_for("forge", "1.20.1").unwrap().len(), FORGE.len());
        assert_eq!(jar_for("neoforge", "1.20.1").unwrap().len(), FORGE.len());
        assert_eq!(jar_for("neoforge", "1.21.1").unwrap().len(), NEOFORGE.len());
    }

    #[test]
    fn status_lines() {
        assert_eq!(status_for("ready 12").unwrap(), "Minecraft prêt – 12 mods (SolvarixSync)");
        assert_eq!(status_for("hello").unwrap(), "Minecraft prêt (SolvarixSync)");
        assert!(status_for("bye").is_none());
    }

    #[tokio::test]
    async fn roundtrip() {
        let (t, mut r) = mpsc::unbounded_channel::<String>();
        let s = Server::start(move |l| { let _ = t.send(l); }).await.unwrap();
        let mut c = tokio::net::TcpStream::connect(("127.0.0.1", s.port)).await.unwrap();
        c.write_all(b"hello 3\n").await.unwrap();
        assert_eq!(r.recv().await.unwrap(), "hello 3");
        s.send("msg salut");
        let mut b = BufReader::new(&mut c).lines();
        assert_eq!(b.next_line().await.unwrap().unwrap(), "msg salut");
        s.close();
    }
}
#[cfg(test)]
mod version_tests {
    use super::*;

    #[test]
    fn fabric_26_4_prend_son_jar() {
        assert!(jar_for("fabric", "26.4").unwrap() == FABRIC_26_4);
        assert!(jar_for("fabric", "26.3.1").unwrap() == FABRIC_26_3);
        assert!(jar_for("fabric", "26.4.1").unwrap() == FABRIC_26_4);
    }
}
