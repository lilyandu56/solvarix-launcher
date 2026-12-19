//! Images du bandeau d'accueil : lecture du dossier `SolvarixLauncher\gallery` (rempli chaque jour par `tools::gallery_fetch`,
//! même dossier et même `stamp.txt` que la version Python). Comme `Hero._set_scene_raw` : images mélangées, au plus 8, de 1000 px de large minimum.
use anyhow::{anyhow, Result};
use base64::Engine;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config;

fn dir() -> PathBuf {
    config::root().join("gallery")
}

fn is_img(p: &Path) -> bool {
    matches!(p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(), Some("jpg" | "jpeg" | "png"))
}

/// (largeur, hauteur) lues dans l'en-tête PNG / JPEG
fn dims(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() > 24 && b.starts_with(&[0x89, b'P', b'N', b'G']) {
        let w = u32::from_be_bytes(b[16..20].try_into().ok()?);
        let h = u32::from_be_bytes(b[20..24].try_into().ok()?);
        return Some((w, h));
    }
    if b.len() > 4 && b[0] == 0xFF && b[1] == 0xD8 {
        let mut i = 2usize;
        while i + 9 < b.len() {
            if b[i] != 0xFF { i += 1; continue; }
            let m = b[i + 1];
            if m == 0xFF { i += 1; continue; }
            if (0xC0..=0xCF).contains(&m) && m != 0xC4 && m != 0xC8 && m != 0xCC {
                let h = u16::from_be_bytes([b[i + 5], b[i + 6]]) as u32;
                let w = u16::from_be_bytes([b[i + 7], b[i + 8]]) as u32;
                return Some((w, h));
            }
            if m == 0xD8 || m == 0x01 || (0xD0..=0xD7).contains(&m) { i += 2; continue; }
            i += 2 + u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        }
    }
    None
}

fn shuffle<T>(v: &mut [T]) {
    let mut s = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(88172645463325252) | 1;
    for i in (1..v.len()).rev() {
        s ^= s << 13; s ^= s >> 7; s ^= s << 17;
        v.swap(i, (s % (i as u64 + 1)) as usize);
    }
}

/// Noms de fichiers (mélangés, au plus `n`) des images de plus de 1000 px de large
pub fn list(n: usize) -> Vec<String> {
    let mut fs: Vec<PathBuf> = std::fs::read_dir(dir()).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| is_img(p)).collect()).unwrap_or_default();
    shuffle(&mut fs);
    let mut out = Vec::new();
    for f in fs {
        if out.len() >= n { break; }
        let Ok(b) = std::fs::read(&f) else { continue };
        if dims(&b).map_or(true, |(w, _)| w < 1000) { continue; }
        if let Some(name) = f.file_name().and_then(|s| s.to_str()) { out.push(name.to_string()); }
    }
    out
}

/// Une image de la galerie en data URL (l'interface la réduit à 1280 px de large)
pub fn image(name: &str) -> Result<String> {
    if name.is_empty() || name.contains(['/', '\\']) || name.contains("..") { return Err(anyhow!("nom invalide")); }
    let p = dir().join(name);
    if !is_img(&p) { return Err(anyhow!("format non pris en charge")); }
    let b = std::fs::read(&p)?;
    let mime = if name.to_ascii_lowercase().ends_with(".png") { "image/png" } else { "image/jpeg" };
    Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(b)))
}
