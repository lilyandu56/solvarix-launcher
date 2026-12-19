//! Connexion Microsoft -> Xbox Live -> XSTS -> Minecraft (flux « device code ») et comptes hors-ligne.
use anyhow::{anyhow, bail, Result};
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::config::Account;
use crate::net::client;

const MS_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/";
const MS_SCOPE: &str = "XboxLive.signin offline_access";

/// Même UUID que la version Python (UUID v3 de "OfflinePlayer:<pseudo>")
pub fn offline_uuid(name: &str) -> String {
    let d: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}").as_bytes()).into();
    uuid::Builder::from_md5_bytes(d).into_uuid().to_string()
}

#[derive(Serialize, Deserialize, Clone)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    #[serde(default = "d_interval")]
    pub interval: u64,
    #[serde(default = "d_expires")]
    pub expires_in: u64,
    #[serde(default)]
    pub message: String,
}
fn d_interval() -> u64 { 5 }
fn d_expires() -> u64 { 900 }

pub async fn device_start(client_id: &str) -> Result<DeviceCode> {
    let r = client().post(format!("{MS_URL}devicecode")).form(&[("client_id", client_id), ("scope", MS_SCOPE)]).send().await?;
    let ok = r.status().is_success();
    let v: Value = r.json().await?;
    if !ok {
        bail!("{}", v["error_description"].as_str().unwrap_or("Connexion Microsoft refusée"));
    }
    Ok(serde_json::from_value(v)?)
}

pub async fn device_poll(client_id: &str, dc: &DeviceCode, cancel: &AtomicBool) -> Result<Value> {
    let t0 = Instant::now();
    let mut interval = dc.interval.max(1);
    while t0.elapsed().as_secs() < dc.expires_in {
        tokio::time::sleep(Duration::from_secs(interval)).await;
        if cancel.load(Ordering::Relaxed) {
            bail!("Connexion annulée.");
        }
        let r: Value = client().post(format!("{MS_URL}token"))
            .form(&[("grant_type", "urn:ietf:params:oauth:grant-type:device_code"), ("client_id", client_id), ("device_code", &dc.device_code)])
            .send().await?.json().await?;
        if r.get("access_token").is_some() {
            return Ok(r);
        }
        match r["error"].as_str() {
            Some("authorization_pending") => {}
            Some("slow_down") => interval += 5,
            _ => bail!("{}", r["error_description"].as_str().or(r["error"].as_str()).unwrap_or("Erreur de connexion")),
        }
    }
    bail!("Connexion annulée ou code expiré.")
}

async fn ms_refresh(client_id: &str, rt: &str) -> Result<Value> {
    let r: Value = client().post(format!("{MS_URL}token"))
        .form(&[("grant_type", "refresh_token"), ("client_id", client_id), ("refresh_token", rt), ("scope", MS_SCOPE)])
        .send().await?.json().await?;
    if r.get("access_token").is_none() {
        bail!("Session Microsoft expirée, reconnecte-toi ({})", r["error"].as_str().unwrap_or(""));
    }
    Ok(r)
}

#[derive(Clone)]
pub struct Cosmetic {
    pub id: String,
    pub state: String,
    pub url: String,
    pub alias: String,
    pub variant: String,
}

#[derive(Clone)]
pub struct McProfile {
    pub access_token: String,
    pub name: String,
    pub id: String,
    pub skins: Vec<Cosmetic>,
    pub capes: Vec<Cosmetic>,
}

fn xerr(code: u64) -> String {
    match code {
        2148916233 => "Ce compte Microsoft n'a pas de profil Xbox (crée-le sur xbox.com).".into(),
        2148916235 => "Xbox Live n'est pas disponible dans ton pays.".into(),
        2148916238 => "Compte enfant : ajoute-le à une famille Microsoft pour jouer.".into(),
        c => format!("Erreur XSTS {c}"),
    }
}

pub async fn mc_from_ms(ms_access: &str) -> Result<McProfile> {
    let c = client();
    let x: Value = c.post("https://user.auth.xboxlive.com/user/authenticate")
        .json(&json!({"Properties": {"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={ms_access}")},
                      "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT"}))
        .send().await?.error_for_status()?.json().await?;
    let xt = x["Token"].as_str().ok_or_else(|| anyhow!("Xbox Live : réponse invalide"))?;
    let uhs = x.pointer("/DisplayClaims/xui/0/uhs").and_then(Value::as_str).ok_or_else(|| anyhow!("Xbox Live : réponse invalide"))?;
    let s = c.post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .json(&json!({"Properties": {"SandboxId": "RETAIL", "UserTokens": [xt]}, "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT"}))
        .send().await?;
    if s.status().as_u16() == 401 {
        let e: Value = s.json().await.unwrap_or_default();
        bail!(xerr(e["XErr"].as_u64().unwrap_or(0)));
    }
    let s: Value = s.error_for_status()?.json().await?;
    let m = c.post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&json!({"identityToken": format!("XBL3.0 x={uhs};{}", s["Token"].as_str().unwrap_or(""))}))
        .send().await?;
    if m.status().as_u16() == 403 {
        bail!("AzureAppNotPermitted : cet ID d'application Azure n'est pas approuvé par Mojang pour l'API Minecraft.");
    }
    let m: Value = m.error_for_status()?.json().await?;
    let tok = m["access_token"].as_str().ok_or_else(|| anyhow!("Minecraft : jeton manquant"))?.to_owned();
    mc_profile(&tok).await
}

pub async fn mc_profile(token: &str) -> Result<McProfile> {
    let p = client().get("https://api.minecraftservices.com/minecraft/profile").bearer_auth(token).send().await?;
    if p.status().as_u16() == 404 {
        bail!("Ce compte Microsoft ne possède pas Minecraft: Java Edition.");
    }
    let p: Value = p.error_for_status()?.json().await?;
    let cosmetics = |key: &str| p[key].as_array().into_iter().flatten().map(|x| Cosmetic {
        id: x["id"].as_str().unwrap_or("").to_owned(),
        state: x["state"].as_str().unwrap_or("").to_owned(),
        url: x["url"].as_str().unwrap_or("").to_owned(),
        alias: x["alias"].as_str().unwrap_or("").to_owned(),
        variant: x["variant"].as_str().unwrap_or("").to_owned(),
    }).collect();
    Ok(McProfile {
        access_token: token.to_owned(),
        name: p["name"].as_str().unwrap_or("").into(),
        id: p["id"].as_str().unwrap_or("").into(),
        skins: cosmetics("skins"),
        capes: cosmetics("capes"),
    })
}

/// Applique un résultat de connexion Microsoft au compte
pub async fn finish_login(acct: &mut Account, ms_token: &Value) -> Result<McProfile> {
    let prof = mc_from_ms(ms_token["access_token"].as_str().unwrap_or("")).await?;
    acct.mode = "microsoft".into();
    acct.flow = "device".into();
    acct.username = prof.name.clone();
    acct.uuid = prof.id.clone();
    acct.token = prof.access_token.clone();
    if let Some(r) = ms_token["refresh_token"].as_str() {
        acct.refresh = r.into();
    }
    Ok(prof)
}

/// (pseudo, uuid, jeton) prêts pour le lancement ; rafraîchit la session Microsoft
pub async fn session(acct: &mut Account) -> Result<(String, String, String)> {
    if acct.mode != "microsoft" {
        let name = if acct.offline_name.is_empty() { "Player".to_owned() } else { acct.offline_name.clone() };
        let id = offline_uuid(&name);
        return Ok((name, id, "0".into()));
    }
    if acct.client_id.is_empty() || acct.refresh.is_empty() {
        bail!("Compte Microsoft non connecté (Paramètres > Comptes)");
    }
    let t = ms_refresh(&acct.client_id, &acct.refresh).await?;
    finish_login(acct, &t).await?;
    Ok((acct.username.clone(), acct.uuid.clone(), acct.token.clone()))
}
