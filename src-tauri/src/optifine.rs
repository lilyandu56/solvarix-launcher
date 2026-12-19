//! OptiFine en profil autonome (comme l'installeur officiel) : téléchargement via BMCLAPI, patch du jar vanilla
//! avec optifine.Patcher, version.json héritant de Minecraft et lancé par launchwrapper.
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::io::Read;
use std::path::Path;

use crate::forge::{java_run, lib_file};
use crate::install;
use crate::net::{self, Reporter};

const BMCL: &str = "https://bmclapi2.bangbang93.com/optifine";

/// Pas de pré-version (« pre » dans le patch)
pub fn stable(x: &Value) -> bool {
    !x["patch"].as_str().unwrap_or("").to_lowercase().contains("pre")
}

/// "E7" -> (1, "E", 7) : d'abord le nombre de lettres, puis les lettres, puis le numéro (comme _patch_key)
fn patch_key(p: &str) -> (usize, String, u64) {
    let letters: String = p.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    let digits: String = p[letters.len()..].chars().take_while(|c| c.is_ascii_digit()).collect();
    (letters.len(), letters.to_uppercase(), digits.parse().unwrap_or(0))
}

/// Dernière version stable (type HD_U de préférence, jamais de pré-version)
pub fn pick(builds: &[Value]) -> Option<&Value> {
    builds.iter()
        .filter(|x| stable(x) && x["type"].as_str().is_some_and(|s| !s.is_empty()) && x["patch"].as_str().is_some_and(|s| !s.is_empty()))
        .max_by_key(|x| {
            let t = x["type"].as_str().unwrap_or("");
            (t == "HD_U", patch_key(x["patch"].as_str().unwrap_or("")), t.to_owned())
        })
}

fn mc_key(s: &str) -> Vec<u32> {
    s.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// Installe OptiFine pour `mcv` et retourne l'id de version (ex : 1.21.1-OptiFine_HD_U_J1)
pub async fn install(mc: &Path, mcv: &str, rep: &Reporter) -> Result<String> {
    install::ensure_vanilla_json(mc, mcv, rep).await?;
    let vanilla = install::install_files(mc, mcv, rep).await?;
    let java = install::ensure_java(mc, &vanilla, rep).await?;

    rep.status(&format!("Recherche d'OptiFine pour {mcv}..."));
    let builds: Value = net::get_json(&format!("{BMCL}/{mcv}")).await?;
    let Some(o) = pick(builds.as_array().map(Vec::as_slice).unwrap_or(&[])) else {
        let mut sup: Vec<String> = crate::forge::supported_versions("optifine").await.unwrap_or_default()
            .into_iter().filter(|v| v.starts_with("1.") && v.split('.').all(|p| p.parse::<u32>().is_ok())).collect();
        sup.sort_by_key(|v| mc_key(v));
        bail!("OptiFine n'a pas de version stable pour Minecraft {mcv}.{}",
              sup.last().map(|s| format!(" Choisis une version prise en charge (la plus récente : {s}).")).unwrap_or_default());
    };
    let (typ, patch) = (o["type"].as_str().unwrap_or(""), o["patch"].as_str().unwrap_or(""));
    let ver = format!("{mcv}_{typ}_{patch}");
    let vid = format!("{mcv}-OptiFine_{typ}_{patch}");

    rep.status(&format!("Téléchargement d'OptiFine {ver}..."));
    let data = net::get_bytes(&format!("{BMCL}/{mcv}/{typ}/{patch}")).await?;
    let tmp = std::env::temp_dir().join(format!("solvarix-optifine-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&tmp)?;
    let res = async {
        let jar = tmp.join(format!("OptiFine_{ver}.jar"));
        std::fs::write(&jar, &data)?;
        let mut z = zip::ZipArchive::new(std::fs::File::open(&jar)?).context("fichier OptiFine invalide")?;
        let vjar = install::version_dir(mc, mcv).join(format!("{mcv}.jar"));
        if !vjar.is_file() {
            bail!("Le jar de Minecraft {mcv} est introuvable : {}", vjar.display());
        }
        let lib = lib_file(mc, &format!("optifine:OptiFine:{ver}")).ok_or_else(|| anyhow!("version OptiFine invalide"))?;
        std::fs::create_dir_all(lib.parent().unwrap())?;
        rep.status("Patch d'OptiFine...");
        let args: Vec<String> = vec!["-cp".into(), jar.display().to_string(), "optifine.Patcher".into(),
                                     vjar.display().to_string(), jar.display().to_string(), lib.display().to_string()];
        let out = java_run(&java, &args, &tmp).await.map_err(|e| anyhow!("Patch OptiFine en échec ({e})"))?;
        if std::fs::metadata(&lib).map(|m| m.len()).unwrap_or(0) < 1000 {
            bail!("Patch OptiFine en échec : {}", out.chars().rev().take(300).collect::<String>().chars().rev().collect::<String>());
        }
        let mut libs = vec![json!({"name": format!("optifine:OptiFine:{ver}")})];
        // launchwrapper fourni par OptiFine (versions récentes), sinon celui de Mojang
        let lw = (0..z.len()).find_map(|i| {
            let n = z.by_index(i).ok()?.name().to_owned();
            let f = n.rsplit('/').next()?.to_owned();
            let v = f.strip_prefix("launchwrapper-of-")?.strip_suffix(".jar")?.to_owned();
            (!v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.')).then_some((n, v))
        });
        if let Some((name, lv)) = lw {
            let mut buf = Vec::new();
            z.by_name(&name)?.read_to_end(&mut buf)?;
            let dst = lib_file(mc, &format!("optifine:launchwrapper-of:{lv}")).unwrap();
            std::fs::create_dir_all(dst.parent().unwrap())?;
            std::fs::write(dst, buf)?;
            libs.push(json!({"name": format!("optifine:launchwrapper-of:{lv}")}));
        } else {
            libs.push(json!({"name": "net.minecraft:launchwrapper:1.12", "url": "https://libraries.minecraft.net/"}));
        }
        let vj = install::read_version(mc, mcv)?;
        let mut data = json!({
            "id": vid, "inheritsFrom": mcv, "type": "release", "time": vj["time"].as_str().unwrap_or(""),
            "releaseTime": vj["releaseTime"].as_str().unwrap_or(""), "mainClass": "net.minecraft.launchwrapper.Launch", "libraries": libs,
        });
        if vj.get("arguments").is_some() {
            data["arguments"] = json!({"game": ["--tweakClass", "optifine.OptiFineTweaker"]});
        } else {
            data["minecraftArguments"] = json!(format!("{} --tweakClass optifine.OptiFineTweaker", vj["minecraftArguments"].as_str().unwrap_or("")));
        }
        let p = install::version_json(mc, &vid);
        std::fs::create_dir_all(p.parent().unwrap())?;
        std::fs::write(&p, serde_json::to_vec_pretty(&data)?)?;
        // jar de version copié comme le fait le launcher officiel (versions/<id>/<id>.jar)
        let vdst = install::version_dir(mc, &vid).join(format!("{vid}.jar"));
        if std::fs::metadata(&vdst).map(|m| m.len()).unwrap_or(0) == 0 {
            std::fs::copy(&vjar, &vdst)?;
        }
        Ok(vid.clone())
    }.await;
    let _ = std::fs::remove_dir_all(&tmp);
    res
}
