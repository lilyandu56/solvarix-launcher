//! Minecraft Bedrock (Windows 10/11) : détection du jeu officiel installé (Microsoft Store / Xbox), lancement,
//! connexion directe à un serveur, dossiers de contenu et import de .mcworld / .mcpack / .mcaddon / .mctemplate.
//! Le launcher ne télécharge ni ne modifie le jeu : il lance l'installation officielle du joueur (licence requise).
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

const PKG_RELEASE: &str = "Microsoft.MinecraftUWP";
const PKG_PREVIEW: &str = "Microsoft.MinecraftWindowsBeta";
const FAMILY_SUFFIX: &str = "_8wekyb3d8bbwe";
const STORE_RELEASE: &str = "9NBLGGH2JHXJ";
const STORE_PREVIEW: &str = "9P5X4QVLC2XR";
const SUBDIRS: &[&str] = &[
    "", "minecraftWorlds", "resource_packs", "behavior_packs", "skin_packs",
    "development_resource_packs", "development_behavior_packs",
];

#[derive(Serialize, Default, Clone)]
pub struct Edition {
    pub installed: bool,
    pub version: String,
    pub family: String,
    pub data_dir: String,
    pub worlds: usize,
}

#[derive(Serialize, Default, Clone)]
pub struct Info {
    pub supported: bool,
    pub release: Edition,
    pub preview: Edition,
}

#[cfg(windows)]
fn packages() -> Vec<(String, String, String)> {
    use std::os::windows::process::CommandExt;
    let script = "Get-AppxPackage -Name 'Microsoft.Minecraft*' | ForEach-Object { $_.Name + '|' + $_.Version + '|' + $_.PackageFamilyName }";
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output();
    let Ok(out) = out else { return vec![] };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut p = l.trim().split('|');
            Some((p.next()?.to_string(), p.next()?.to_string(), p.next()?.to_string()))
        })
        .collect()
}

#[cfg(not(windows))]
fn packages() -> Vec<(String, String, String)> {
    vec![]
}

/// Dossier `com.mojang` : version GDK (%APPDATA%\Minecraft Bedrock[ Preview]) en priorité, sinon ancienne version UWP (%LOCALAPPDATA%\Packages).
fn data_dir(preview: bool, family: &str) -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = vec![];
    if let Some(a) = dirs::data_dir() {
        let n = if preview { "Minecraft Bedrock Preview" } else { "Minecraft Bedrock" };
        c.push(a.join(n).join("Users").join("Shared").join("games").join("com.mojang"));
    }
    if let Some(l) = dirs::data_local_dir() {
        let fam = if family.is_empty() {
            format!("{}{FAMILY_SUFFIX}", if preview { PKG_PREVIEW } else { PKG_RELEASE })
        } else {
            family.to_string()
        };
        c.push(l.join("Packages").join(fam).join("LocalState").join("games").join("com.mojang"));
    }
    c.into_iter().find(|p| p.is_dir())
}

fn count_dirs(p: &Path) -> usize {
    std::fs::read_dir(p).map(|r| r.filter_map(|e| e.ok()).filter(|e| e.path().is_dir()).count()).unwrap_or(0)
}

fn edition(preview: bool, pk: &[(String, String, String)]) -> Edition {
    let name = if preview { PKG_PREVIEW } else { PKG_RELEASE };
    let Some((_, version, family)) = pk.iter().find(|p| p.0 == name) else { return Edition::default() };
    let dir = data_dir(preview, family);
    Edition {
        installed: true,
        version: version.clone(),
        family: family.clone(),
        worlds: dir.as_ref().map(|d| count_dirs(&d.join("minecraftWorlds"))).unwrap_or(0),
        data_dir: dir.map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
    }
}

pub fn info() -> Info {
    if !cfg!(windows) {
        return Info::default();
    }
    let pk = packages();
    Info { supported: true, release: edition(false, &pk), preview: edition(true, &pk) }
}

/// "hôte" ou "hôte:port" -> (hôte, port). Seuls les caractères d'un nom d'hôte / IP sont acceptés.
fn parse_server(s: &str) -> Result<(String, u16), String> {
    let s = s.trim();
    let (host, port) = match s.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => {
            (h, p.parse::<u16>().map_err(|_| "Port invalide.".to_string())?)
        }
        _ => (s, 19132),
    };
    if host.is_empty() || host.len() > 253 || !host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_') {
        return Err("Adresse de serveur invalide.".into());
    }
    if port == 0 {
        return Err("Port invalide.".into());
    }
    Ok((host.to_string(), port))
}

/// Lance Bedrock (`edition` = "release" ou "preview"). Avec `server`, rejoint directement le serveur (version normale seulement).
pub fn play(edition_name: &str, server: Option<&str>) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Bedrock n'est disponible que sous Windows.".into());
    }
    let preview = edition_name == "preview";
    let info = info();
    let ed = if preview { &info.preview } else { &info.release };
    if !ed.installed {
        return Err("Minecraft Bedrock n'est pas installé : installe-le depuis le Microsoft Store (licence requise).".into());
    }
    if let Some(s) = server.map(str::trim).filter(|s| !s.is_empty()) {
        if preview {
            return Err("La connexion directe à un serveur n'est disponible que pour Bedrock (version normale).".into());
        }
        let (host, port) = parse_server(s)?;
        return open::that_detached(format!("minecraft://connect/?serverUrl={host}&serverPort={port}")).map_err(|e| e.to_string());
    }
    Command::new("explorer.exe")
        .arg(format!("shell:AppsFolder\\{}!App", ed.family))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Ouvre un sous-dossier de `com.mojang` (liste blanche) dans l'explorateur.
pub fn open_dir(edition_name: &str, sub: &str) -> Result<(), String> {
    if !SUBDIRS.contains(&sub) {
        return Err("Dossier inconnu.".into());
    }
    let info = info();
    let ed = if edition_name == "preview" { &info.preview } else { &info.release };
    if ed.data_dir.is_empty() {
        return Err("Dossier Bedrock introuvable : lance le jeu une première fois.".into());
    }
    let p = PathBuf::from(&ed.data_dir).join(sub);
    std::fs::create_dir_all(&p).map_err(|e| e.to_string())?;
    open::that_detached(p).map_err(|e| e.to_string())
}

/// Ouvre chaque fichier avec Bedrock (association Windows .mcworld / .mcpack / .mcaddon / .mctemplate).
pub fn import(files: &[PathBuf]) -> Result<usize, String> {
    let mut n = 0;
    for f in files {
        let ok = f.extension().and_then(|e| e.to_str()).map(|e| {
            matches!(e.to_ascii_lowercase().as_str(), "mcworld" | "mcpack" | "mcaddon" | "mctemplate")
        });
        if ok == Some(true) {
            open::that_detached(f).map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    Ok(n)
}

/// Page du jeu dans le Microsoft Store.
pub fn store(edition_name: &str) -> Result<(), String> {
    let id = if edition_name == "preview" { STORE_PREVIEW } else { STORE_RELEASE };
    open::that_detached(format!("ms-windows-store://pdp/?productid={id}")).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serveur() {
        assert_eq!(parse_server("play.exemple.net").unwrap(), ("play.exemple.net".into(), 19132));
        assert_eq!(parse_server(" 192.168.1.5:25565 ").unwrap(), ("192.168.1.5".into(), 25565));
        assert!(parse_server("a&b").is_err());
        assert!(parse_server("hote:99999").is_err());
        assert!(parse_server("").is_err());
    }
}
