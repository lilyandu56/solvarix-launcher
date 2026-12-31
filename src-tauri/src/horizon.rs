use anyhow::{anyhow, ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tokio::process::Command;

const VERSION: &str = "0.2.168";

fn package() -> Result<(&'static str, &'static str, &'static str)> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Ok(("linux-x86_64.tar.gz", "e917b85261174e209c7c39d46e8306efddedb7463b9c4973317cc6c12b025637", "horizon-launcher")),
        ("macos", "aarch64") => Ok(("macos-arm64.zip", "30e487e375a1b5475a3a9d64734ddd88e773d56cf8ca2dbf6bc76c2bdc3c87ae", "Horizon.app/Contents/MacOS/horizon-launcher")),
        ("macos", "x86_64") => Ok(("macos-x64.zip", "e133706f6d84fcb667ede7fe2ff1cf9e94142daf3ecbe78dcad2acbc1ec631ee", "Horizon.app/Contents/MacOS/horizon-launcher")),
        ("windows", "x86_64") => Ok(("windows-x64.zip", "940e10ae0d9a7c609f8b0eb29c8fe1b80b311cc353ac8332b481ee6e159ffedc", "horizon-launcher.exe")),
        ("windows", "aarch64") => Ok(("windows-arm64.zip", "9fdb649571aa643f71d9802dddac994bb1ff2673b14c7eb1a5fa8f22e15f6c67", "horizon-launcher.exe")),
        _ => Err(anyhow!("Horizon ne propose pas de lanceur pour cette architecture.")),
    }
}

fn existing() -> Option<PathBuf> {
    let mut paths = Vec::new();
    if cfg!(windows) {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            paths.push(PathBuf::from(local).join("Programs/Horizon Launcher/horizon-launcher.exe"));
        }
    } else if cfg!(target_os = "macos") {
        let app = "Applications/Horizon.app/Contents/MacOS/horizon-launcher";
        paths.push(Path::new("/").join(app));
        if let Some(home) = dirs::home_dir() { paths.push(home.join(app)); }
    } else {
        paths.extend(["/usr/bin/horizon-launcher", "/usr/local/bin/horizon-launcher"].map(PathBuf::from));
    }
    paths.into_iter().find(|p| p.is_file())
}

pub async fn launcher(rep: &crate::net::Reporter) -> Result<PathBuf> {
    if let Some(path) = existing() { return Ok(path); }
    let (asset, digest, binary) = package()?;
    let root = dirs::data_local_dir().context("Dossier utilisateur introuvable")?.join("Solvarix/horizon");
    let dest = root.join(format!("{VERSION}-{}", std::env::consts::ARCH));
    if dest.join(binary).is_file() { return Ok(dest.join(binary)); }
    rep.status("Installation du lanceur Horizon...");
    let stage = root.join(uuid::Uuid::new_v4().to_string());
    tokio::fs::create_dir_all(&stage).await?;
    let result: Result<()> = async {
        let url = format!("https://github.com/horizon-rust/horizon/releases/download/launcher%40{VERSION}/horizon-launcher-{asset}");
        let bytes = reqwest::get(url).await?.error_for_status()?.bytes().await?;
        ensure!(hex::encode(Sha256::digest(&bytes)) == digest, "Téléchargement Horizon incomplet ou modifié");
        let archive = stage.join("package");
        tokio::fs::write(&archive, bytes).await?;
        let mut unpack = if cfg!(target_os = "macos") {
            let mut cmd = Command::new("/usr/bin/ditto");
            cmd.args(["-x", "-k"]).arg(&archive).arg(&stage); cmd
        } else {
            let mut cmd = Command::new(if cfg!(windows) { "tar.exe" } else { "/usr/bin/tar" });
            cmd.arg("-xf").arg(&archive).arg("-C").arg(&stage); cmd
        };
        ensure!(unpack.status().await?.success() && stage.join(binary).is_file(), "Extraction de Horizon impossible");
        tokio::fs::remove_file(archive).await?;
        if let Err(e) = tokio::fs::rename(&stage, &dest).await {
            if !dest.join(binary).is_file() { return Err(e.into()); }
        }
        Ok(())
    }.await;
    if stage.exists() { let _ = tokio::fs::remove_dir_all(&stage).await; }
    result?;
    Ok(dest.join(binary))
}
