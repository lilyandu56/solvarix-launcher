//! Multi-comptes. Le compte actif reste dans `Config.account` (tout le reste du launcher n'a pas changé) ;
//! les autres comptes sont rangés dans config.json sous `accounts`. Limite : 2 comptes, plus 1 emplacement
//! achetable en Boutique par mois (compteur `account_slots`, mois du dernier achat `account_slot_month`).
use serde_json::{json, Value};
use tauri::State;

use crate::config::{Account, Config};
use crate::{AppState, Res};

pub const BASE_SLOTS: usize = 2;

fn linked(a: &Account) -> bool { !a.refresh.is_empty() && !a.uuid.is_empty() }

fn name_of(a: &Account) -> String {
    let n = if linked(a) && !a.username.is_empty() { a.username.clone() } else if !a.offline_name.is_empty() { a.offline_name.clone() } else { a.username.clone() };
    if n.is_empty() { "Player".into() } else { n }
}

/// Identité d'un compte : le compte Microsoft par son UUID, le compte hors-ligne par son pseudo
pub fn key_of(a: &Account) -> String {
    if linked(a) { format!("ms:{}", a.uuid) } else { format!("off:{}", name_of(a).to_lowercase()) }
}

/// Compte par défaut jamais personnalisé : il ne prend pas d'emplacement quand on en ajoute un autre
fn pristine(a: &Account) -> bool { !linked(a) && a.offline_name.is_empty() && a.token.is_empty() }

fn stored(c: &Config) -> Vec<Account> {
    c.extra.get("accounts").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
}
fn set_stored(c: &mut Config, list: Vec<Account>) {
    if list.is_empty() { c.extra.remove("accounts"); } else { c.extra.insert("accounts".into(), serde_json::to_value(list).unwrap_or(Value::Null)); }
}
fn bought(c: &Config) -> usize { c.extra.get("account_slots").and_then(Value::as_u64).unwrap_or(0).min(60) as usize }
pub fn max_accounts(c: &Config) -> usize { BASE_SLOTS + bought(c) }
fn month() -> String { chrono::Utc::now().format("%Y-%m").to_string() }

fn view(a: &Account, active: bool) -> Value {
    json!({ "key": key_of(a), "name": name_of(a), "microsoft": linked(a), "mode": if active { a.mode.clone() } else if linked(a) { "microsoft".into() } else { "offline".to_string() }, "uuid": a.uuid, "active": active })
}

pub fn summary(c: &Config) -> Value {
    let list = stored(c);
    let used = list.len() + 1;
    let mut accounts = vec![view(&c.account, true)];
    accounts.extend(list.iter().map(|a| view(a, false)));
    let this_month = month();
    let can_buy = c.extra.get("account_slot_month").and_then(Value::as_str) != Some(this_month.as_str());
    json!({ "accounts": accounts, "used": used, "max": max_accounts(c), "base": BASE_SLOTS, "bought": bought(c), "can_buy": can_buy, "month": this_month })
}

fn limit_msg(c: &Config) -> String {
    format!("Limite de {} comptes atteinte. Tu peux acheter 1 emplacement de plus par mois dans la Boutique.", max_accounts(c))
}

/// Met `new` comme compte actif. `add` = on garde l'ancien compte actif dans la liste (si la limite le permet)
pub fn install_active(c: &mut Config, new: Account, add: bool) -> Result<(), String> {
    let nk = key_of(&new);
    let mut list = stored(c);
    list.retain(|a| key_of(a) != nk);
    let cur = c.account.clone();
    if add && key_of(&cur) != nk && !pristine(&cur) {
        if list.len() + 2 > max_accounts(c) { return Err(limit_msg(c)); }
        list.push(cur);
    }
    c.account = new;
    set_stored(c, list);
    Ok(())
}

pub fn can_add(c: &Config) -> Result<(), String> {
    if pristine(&c.account) || stored(c).len() + 2 <= max_accounts(c) { Ok(()) } else { Err(limit_msg(c)) }
}

#[tauri::command]
pub fn accounts_list(state: State<AppState>) -> Value { summary(&state.cfg()) }

#[tauri::command]
pub fn account_add_offline(state: State<AppState>, name: String) -> Res<Value> {
    let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(16).collect();
    if name.len() < 3 { return Err("Le pseudo doit faire entre 3 et 16 caractères (lettres, chiffres, _).".into()); }
    state.edit(|c| {
        can_add(c)?;
        let mut a = Account::default();
        a.client_id = c.account.client_id.clone();
        a.username = name.clone();
        a.offline_name = name;
        install_active(c, a, true)?;
        Ok::<Value, String>(summary(c))
    })?
}

#[tauri::command]
pub fn account_switch(state: State<AppState>, key: String) -> Res<Value> {
    state.edit(|c| {
        let mut list = stored(c);
        let i = list.iter().position(|a| key_of(a) == key).ok_or("Compte introuvable.")?;
        let next = list.remove(i);
        list.push(std::mem::replace(&mut c.account, next));
        set_stored(c, list);
        Ok::<Value, String>(summary(c))
    })?
}

#[tauri::command]
pub fn account_remove(state: State<AppState>, key: String) -> Res<Value> {
    state.edit(|c| {
        let mut list = stored(c);
        let n = list.len();
        list.retain(|a| key_of(a) != key);
        if list.len() == n { return Err("Compte introuvable (le compte actif ne peut pas être retiré : change de compte d'abord).".to_string()); }
        set_stored(c, list);
        Ok::<Value, String>(summary(c))
    })?
}

/// Appelé par la Boutique une fois les Rix payés : 1 emplacement de plus, 1 achat maximum par mois
#[tauri::command]
pub fn account_slot_buy(state: State<AppState>) -> Res<Value> {
    state.edit(|c| {
        let m = month();
        if c.extra.get("account_slot_month").and_then(Value::as_str) == Some(m.as_str()) {
            return Err("Tu as déjà acheté ton emplacement de ce mois-ci. Reviens le mois prochain.".to_string());
        }
        let n = bought(c) + 1;
        c.extra.insert("account_slots".into(), json!(n));
        c.extra.insert("account_slot_month".into(), json!(m));
        Ok::<Value, String>(summary(c))
    })?
}
#[cfg(test)]
mod tests {
    use super::*;

    fn ms(uuid: &str) -> Account {
        let mut a = Account::default();
        a.uuid = uuid.into();
        a.refresh = "r".into();
        a.username = format!("ms{}", uuid);
        a
    }
    fn off(name: &str) -> Account {
        let mut a = Account::default();
        a.offline_name = name.into();
        a.username = name.into();
        a
    }

    #[test]
    fn limite_de_deux_comptes_puis_achat() {
        let mut c = Config::default();
        c.account = off("alice");
        assert_eq!(max_accounts(&c), 2);
        install_active(&mut c, off("bob"), true).unwrap(); // alice garde sa place
        assert_eq!(summary(&c)["used"], 2);
        assert!(can_add(&c).is_err(), "3e compte refusé sans achat");
        assert!(install_active(&mut c, ms("111"), true).is_err());
        // achat : +1 emplacement, le mois suivant encore possible
        c.extra.insert("account_slots".into(), json!(1));
        assert_eq!(max_accounts(&c), 3);
        install_active(&mut c, ms("111"), true).unwrap();
        assert_eq!(summary(&c)["used"], 3);
        assert!(can_add(&c).is_err());
    }

    #[test]
    fn pas_de_doublon_et_switch() {
        let mut c = Config::default();
        c.account = off("alice");
        install_active(&mut c, off("bob"), true).unwrap();
        install_active(&mut c, off("alice"), true).unwrap(); // retour à alice : pas de doublon
        assert_eq!(summary(&c)["used"], 2);
        let list = stored(&c);
        assert_eq!(list.len(), 1);
        assert_eq!(key_of(&c.account), "off:alice");
    }

    #[test]
    fn achat_une_fois_par_mois() {
        let mut c = Config::default();
        c.extra.insert("account_slot_month".into(), json!(month()));
        assert_eq!(summary(&c)["can_buy"], json!(false));
    }
}
