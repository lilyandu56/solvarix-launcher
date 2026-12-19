//! Discord Rich Presence : affiche l'instance/le monde en cours sur le profil Discord de l'utilisateur.
//! Best-effort : si Discord n'est pas lancé, la connexion échoue silencieusement (pas d'erreur visible).
use discord_rich_presence::activity::{Activity, Assets, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use std::sync::Mutex;

const CLIENT_ID: &str = "1571287916653715527"; // Application ID Discord de SolvarixLauncher (public, identique pour tous les joueurs)
const ICON: &str = "solvarix_logo";

pub struct Presence {
    client: Mutex<Option<DiscordIpcClient>>,
}

impl Default for Presence {
    fn default() -> Self {
        Presence { client: Mutex::new(None) }
    }
}

impl Presence {
    /// Connecte (si besoin) et affiche l'état courant. Ne renvoie jamais d'erreur bloquante.
    pub fn set(&self, state: &str, details: &str, started_at: i64) {
        let mut guard = self.client.lock().unwrap();
        if guard.is_none() {
            if let Ok(mut c) = DiscordIpcClient::new(CLIENT_ID) {
                if c.connect().is_ok() {
                    *guard = Some(c);
                }
            }
        }
        if let Some(c) = guard.as_mut() {
            let act = Activity::new()
                .state(state)
                .details(details)
                .assets(Assets::new().large_image(ICON).large_text("Solvarix Launcher"))
                .timestamps(Timestamps::new().start(started_at));
            if c.set_activity(act).is_err() {
                *guard = None; // connexion perdue : on retentera au prochain appel
            }
        }
    }

    /// Présence « au repos » : le joueur est dans le launcher, sans partie en cours
    pub fn idle(&self) {
        self.set("Dans le launcher", "SolvarixLauncher", chrono::Utc::now().timestamp());
    }

    /// Efface la présence (fin de partie / fermeture du launcher)
    pub fn clear(&self) {
        let mut guard = self.client.lock().unwrap();
        if let Some(c) = guard.as_mut() {
            let _ = c.clear_activity();
        }
        *guard = None;
    }
}
