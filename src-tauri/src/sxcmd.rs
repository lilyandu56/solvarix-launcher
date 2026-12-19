//! Commandes `/sx` et `/solvarix` tapees dans le chat Minecraft.
//! Le mod envoie `cmd <arguments>` ; le launcher repond `msg <texte>`, affiche dans le chat du jeu.

use std::sync::atomic::{AtomicU32, Ordering};

/// Nombre de mods signale par le mod au demarrage (0 = inconnu).
static MODS: AtomicU32 = AtomicU32::new(0);

/// Memorise le nombre de mods de la partie en cours (ligne `ready N` envoyee par le mod).
pub fn note_ready(line: &str) {
    if let Some(n) = line.strip_prefix("ready ").and_then(|v| v.trim().parse::<u32>().ok()) {
        MODS.store(n, Ordering::Relaxed);
    }
}

/// Texte de reponse a une commande ; `args` est ce qui suit `/sx` ou `/solvarix`.
pub fn reply(args: &str) -> String {
    match args.trim().to_lowercase().as_str() {
        "" | "aide" | "help" => "Commandes : /sx version, /sx statut, /sx aide (aussi /solvarix ...)".into(),
        "version" => format!("Solvarix {}", env!("CARGO_PKG_VERSION")),
        "statut" | "status" => match MODS.load(Ordering::Relaxed) {
            0 => "Launcher connecte. Mods : inconnu".into(),
            n => format!("Launcher connecte. Mods charges : {n}"),
        },
        other => format!("Commande inconnue : {other}. Tape /sx aide."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aide_par_defaut() {
        assert!(reply("").starts_with("Commandes"));
        assert!(reply("  AIDE ").starts_with("Commandes"));
    }

    #[test]
    fn version_et_commande_inconnue() {
        assert!(reply("version").starts_with("Solvarix "));
        assert!(reply("xyz").contains("inconnue"));
    }

    #[test]
    fn statut_utilise_le_nombre_de_mods() {
        note_ready("ready 42");
        assert!(reply("statut").ends_with("42"));
    }
}