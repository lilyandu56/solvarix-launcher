# Solvarix 4 (Rust + Tauri)

Réécriture du launcher Python/PySide6 en Rust (backend) + Tauri 2 (interface web légère, WebView2).
Mêmes données que la version Python : `%USERPROFILE%\SolvarixLauncher\config.json` (instances, compte, réglages ; ancien dossier `SolarLauncher` migré automatiquement) et `.minecraft` partagé.
Les mods sont stockés séparément dans `SolvarixLauncher\instances\<instance>\mods`. Pour les instances qui partagent `.minecraft`, le launcher ne place temporairement dans `.minecraft\mods` que les mods activés de l'instance lancée, puis restaure le dossier partagé à la fermeture du jeu.

## Prérequis
- Rust stable (MSVC) : `winget install Rustlang.Rustup`
- Visual Studio Build Tools (C++), WebView2 (inclus dans Windows 11)

## Commandes (dans `src-tauri`)
```bash
cargo run                       # lancer en développement
cargo test                      # tests unitaires
cargo test --release -- --ignored --nocapture   # tests réels : installe et lance Minecraft (Fabric 1.21.4, 1.12.2)
cargo install tauri-cli --version "^2" --locked  # une fois
cargo tauri build               # exe + installateur NSIS dans target/release/bundle
```

## Organisation
- `src-tauri/src/config.rs` : chemins, config.json compatible Python
- `src-tauri/src/net.rs` : HTTP, téléchargements parallèles vérifiés (SHA-1)
- `src-tauri/src/install.rs` : versions, héritage des loaders, bibliothèques, assets, Java de Mojang, Fabric/Quilt/Legacy Fabric
- `src-tauri/src/launch.rs` : ligne de commande Java, exécution, console (logs XML de log4j remis en texte)
- `src-tauri/src/auth.rs` : Microsoft (device code) -> Xbox -> Minecraft, comptes hors-ligne
- `src-tauri/src/content.rs` : actus Mojang, Modrinth, mods/packs/shaders locaux, skins, sauvegardes des mondes
- `ui/` : interface (HTML/CSS/JS sans bundler) ; `ui/modules/*.js` ajoutent des pages via `Solvarix.registerPage`. Les pages outils regroupent les statistiques, serveurs, mondes, captures de toutes les instances classables par monde, recommandations, boost FPS et partage d'instances. La page Mods permet de choisir explicitement l'instance dont les mods sont activés ou désactivés.

Le skin actif du compte Microsoft est importé après connexion si son PNG correspond aux dimensions Minecraft. L'assistant de la version actuelle fournit des actions rapides du launcher, sans génération IA de mods.
