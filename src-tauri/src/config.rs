//! Dossiers et config.json : même format que la version Python (instances et compte repris tels quels).
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::PathBuf;

pub const APP: &str = "Solvarix";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_CLIENT_ID: &str = "1363d629-5b06-48a9-a5fb-c65de945f13e";
const OLD_CLIENT_IDS: &[&str] = &["57bea4b1-7084-4840-981c-23c4669e7fb4"];

pub fn root() -> PathBuf {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let new_root = home.join("SolvarixLauncher");
    let old_root = home.join("SolarLauncher");
    if old_root.is_dir() && !new_root.exists() {
        return std::fs::rename(&old_root, &new_root).map(|_| new_root).unwrap_or(old_root);
    }
    new_root
}

/// .minecraft officiel : versions / libraries / assets partagés avec les autres launchers
/// Détection : variable SOLVARIX_MC_DIR / MINECRAFT_HOME, puis emplacement par défaut
/// (Windows : C:\Users\<nom>\AppData\Roaming\.minecraft), puis autres emplacements connus
/// (dossier Roaming redirigé, version Microsoft Store, ~/.minecraft...). Résultat mis en cache.
pub fn mc_dir() -> PathBuf {
    static CACHE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    CACHE.get_or_init(detect_mc_dir).clone()
}

fn looks_like_mc(p: &std::path::Path) -> bool {
    p.join("versions").is_dir()
        || p.join("launcher_profiles.json").is_file()
        || p.join("launcher_profiles_microsoft_store.json").is_file()
}

fn mc_candidates() -> Vec<PathBuf> {
    let home = dirs::home_dir().unwrap_or_default();
    let mut v: Vec<PathBuf> = Vec::new();
    for var in ["SOLVARIX_MC_DIR", "MINECRAFT_HOME"] {
        if let Some(p) = std::env::var_os(var) {
            if !p.is_empty() { v.push(PathBuf::from(p)); }
        }
    }
    if cfg!(windows) {
        if let Some(a) = std::env::var_os("APPDATA") { v.push(PathBuf::from(a).join(".minecraft")); }
        v.push(home.join("AppData").join("Roaming").join(".minecraft"));
        if let Some(d) = dirs::data_dir() { v.push(d.join(".minecraft")); }
        if let Some(l) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            v.push(l.join("Packages").join("Microsoft.4297127D64EC6_8wekyb3d8bbwe").join("LocalCache").join("Roaming").join(".minecraft"));
            v.push(l.join(".minecraft"));
        }
        v.push(home.join(".minecraft"));
        if let Some(o) = std::env::var_os("OneDrive").map(PathBuf::from) {
            v.push(o.join("AppData").join("Roaming").join(".minecraft"));
        }
    } else if cfg!(target_os = "macos") {
        v.push(home.join("Library/Application Support/minecraft"));
        v.push(home.join(".minecraft"));
    } else {
        v.push(home.join(".minecraft"));
        v.push(home.join(".var/app/com.mojang.Minecraft/.minecraft"));
        v.push(home.join("snap/mc-installer/current/.minecraft"));
    }
    v
}

fn detect_mc_dir() -> PathBuf {
    let c = mc_candidates();
    c.iter().find(|p| looks_like_mc(p))
        .or_else(|| c.iter().find(|p| p.is_dir()))
        .or_else(|| c.first())
        .cloned()
        .unwrap_or_else(|| PathBuf::from(".minecraft"))
}

pub fn instances_dir() -> PathBuf { root().join("instances") }
pub fn cfg_path() -> PathBuf { root().join("config.json") }
pub fn skins_dir() -> PathBuf { root().join("skins") }
pub fn capes_dir() -> PathBuf { root().join("capes") }
pub fn backups_dir() -> PathBuf { root().join("backups") }
pub fn cache_path() -> PathBuf { root().join("cache.json") }

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Instance {
    pub name: String,
    #[serde(default)]
    pub mc_version: String,
    #[serde(default = "vanilla")]
    pub loader: String,
    #[serde(default = "ram_default")]
    pub ram: u32,
    #[serde(default)]
    pub jvm: String,
    #[serde(default)]
    pub installed_id: String,
    #[serde(default)]
    pub auto: bool,
    /// RAM adaptée au lancement : tout ce qui est libre sur le PC (moins une marge), au lieu d'une valeur fixe
    #[serde(default)]
    pub ram_auto: bool,
    #[serde(default)]
    pub server: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub gamedir: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn vanilla() -> String { "vanilla".into() }
fn ram_default() -> u32 { 4096 }

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Account {
    #[serde(default = "offline")]
    pub mode: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub uuid: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub refresh: String,
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub flow: String,
    #[serde(default)]
    pub offline_name: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn offline() -> String { "offline".into() }

impl Default for Account {
    fn default() -> Self {
        Account {
            mode: offline(), username: "Player".into(), uuid: String::new(), token: String::new(), refresh: String::new(),
            client_id: DEFAULT_CLIENT_ID.into(), flow: String::new(), offline_name: String::new(), extra: Map::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Config {
    #[serde(default)]
    pub instances: Vec<Instance>,
    #[serde(default)]
    pub last: String,
    #[serde(default)]
    pub account: Account,
    /// Réglages libres (shared, keep_open, theme, news_range...) : conservés même s'ils sont inconnus ici
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Config {
    pub fn load() -> Config {
        let mut c: Config = std::fs::read_to_string(cfg_path())
            .ok()
            .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default();
        let a = &mut c.account;
        if OLD_CLIENT_IDS.contains(&a.client_id.as_str()) {
            a.token.clear(); // les anciens jetons ne valent plus rien avec le nouvel ID
            a.refresh.clear();
        }
        if a.client_id.is_empty() || OLD_CLIENT_IDS.contains(&a.client_id.as_str()) {
            a.client_id = DEFAULT_CLIENT_ID.into();
        }
        c
    }

    pub fn save(&self) -> anyhow::Result<()> {
        std::fs::create_dir_all(root())?;
        let tmp = cfg_path().with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(tmp, cfg_path())?;
        Ok(())
    }

    pub fn opt_bool(&self, key: &str, default: bool) -> bool {
        self.extra.get(key).and_then(Value::as_bool).unwrap_or(default)
    }

    pub fn find(&self, name: &str) -> Option<&Instance> {
        self.instances.iter().find(|i| i.name == name)
    }

    pub fn find_mut(&mut self, name: &str) -> Option<&mut Instance> {
        self.instances.iter_mut().find(|i| i.name == name)
    }

    /// Copie envoyée à l'interface : sans les jetons de connexion
    pub fn public(&self) -> Value {
        let mut v = serde_json::to_value(self).unwrap_or(Value::Null);
        if let Some(a) = v.get_mut("account").and_then(Value::as_object_mut) {
            a.remove("token");
            a.remove("refresh");
        }
        if let Some(list) = v.get_mut("accounts").and_then(Value::as_array_mut) {
            for a in list.iter_mut().filter_map(Value::as_object_mut) { a.remove("token"); a.remove("refresh"); }
        }
        v
    }

    pub fn gamedir(&self, inst: &Instance) -> PathBuf {
        if !inst.gamedir.is_empty() {
            PathBuf::from(&inst.gamedir)
        } else if self.opt_bool("shared", true) {
            mc_dir()
        } else {
            instances_dir().join(&inst.name)
        }
    }
}

pub fn ensure_dirs() {
    for d in [root(), mc_dir(), instances_dir()] {
        let _ = std::fs::create_dir_all(d);
    }
}

pub fn total_ram_mb() -> u64 {
    let mut s = sysinfo::System::new();
    s.refresh_memory();
    let mb = s.total_memory() / 1_048_576;
    if mb == 0 { 8192 } else { mb }
}

pub fn resource_snapshot() -> (u64, u64, u32) {
    let mut s = sysinfo::System::new();
    s.refresh_memory();
    let total = s.total_memory() / 1_048_576;
    let total = if total == 0 { 8192 } else { total };
    let available = (s.available_memory() / 1_048_576).min(total);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
    (total, available, threads)
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct ResourceSharing {
    pub enabled: bool,
    pub ram_mb: u64,
    pub cpu_percent: u8,
    pub gpu_enabled: bool,
    pub pause_on_game: bool,
}

impl Default for ResourceSharing {
    fn default() -> Self {
        Self { enabled: false, ram_mb: 0, cpu_percent: 10, gpu_enabled: false, pause_on_game: true }
    }
}

impl ResourceSharing {
    pub fn validate(&self, total_ram_mb: u64) -> Result<(), String> {
        let max_ram_mb = total_ram_mb / 4;
        if self.ram_mb > max_ram_mb {
            return Err(format!("La RAM prêtée ne peut pas dépasser 25 % de la RAM totale ({max_ram_mb} Mo)."));
        }
        if self.cpu_percent > 30 {
            return Err("Le partage CPU ne peut pas dépasser 30 %.".into());
        }
        if self.gpu_enabled {
            return Err("Le partage GPU n'est pas encore disponible.".into());
        }
        Ok(())
    }
}

pub fn safe_name(s: &str) -> String {
    let n: String = s.trim().chars().map(|c| if r#"\/:*?"<>|"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    if n.is_empty() { "instance".into() } else { n }
}

#[cfg(test)]
mod tests {
    use super::ResourceSharing;

    #[test]
    fn resource_sharing_defaults_to_opt_in_off_and_gpu_off() {
        let settings = ResourceSharing::default();
        assert!(!settings.enabled);
        assert!(!settings.gpu_enabled);
        assert!(settings.pause_on_game);
        assert_eq!(settings.cpu_percent, 10);
    }

    #[test]
    fn resource_sharing_enforces_ram_and_cpu_caps() {
        let mut settings = ResourceSharing { ram_mb: 2048, ..Default::default() };
        assert!(settings.validate(8192).is_ok());
        settings.ram_mb = 2049;
        assert!(settings.validate(8192).is_err());
        settings.ram_mb = 0;
        settings.cpu_percent = 31;
        assert!(settings.validate(8192).is_err());
    }

    #[test]
    fn resource_sharing_rejects_gpu_until_detection_is_available() {
        let settings = ResourceSharing { gpu_enabled: true, ..Default::default() };
        assert!(settings.validate(8192).is_err());
    }
}
