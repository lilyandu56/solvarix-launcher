# Nouveautés de Solvarix

## 26.12.3

- **Décorations de saison** : neige à Noël, citrouille à Halloween, œufs à Pâques, feuilles à Thanksgiving, confettis pour l'anniversaire de Minecraft et le Nouvel An, cœurs à la Saint-Valentin. Gratuit, le temps de la saison seulement, et activé de base. Tu peux le couper dans Paramètres. Le calendrier se met à jour tout seul, sans nouvelle version du launcher.
- **Langue du launcher** : français, anglais, espagnol, allemand ou portugais. La langue du PC est choisie au premier lancement, et tu peux la changer dans Paramètres. Ce qui n'est pas encore traduit reste en français.
- **Mods à jour à chaque lancement** : avant le jeu, chaque mod passe tout seul à sa dernière version compatible (Modrinth et CurseForge) ; ceux qui n'ont aucune version pour cette instance sont désactivés et le launcher l'indique (« ils ne seront pas chargés dans cette instance »), avec une recherche de mods similaires. Réglage : Paramètres > Général.
- **RAM adaptée au PC** : case « Adapter la mémoire à la RAM libre du PC » dans chaque instance ; au lancement, Minecraft reçoit toute la RAM libre (moins une marge pour Windows, 80 % du PC et 16 Go au maximum) au lieu d'une valeur fixe.
- **Historique complet des versions** : les versions 1.0.0 à 1.3.5 et les bêtas 3.3.3 à 4.1.0 étaient absentes des nouveautés depuis la réécriture en Rust ; elles sont de retour.
- **Skin en 3D** : la page Skins affiche ton skin en 3D (toutes les couches : chapeau, veste, manches, pantalons), avec ta cape ; rotation à la souris, zoom à la molette, détection automatique du modèle classique ou fin.
- **Capes perso** : tes capes importées sont rangées dans une liste nommée (nom demandé à l'import), utilisables ou supprimables ; une cape Solvarix avec le logo du launcher peut être créée en un clic ; la cape perso s'affiche dans ton jeu pour toutes les versions (visible par toi uniquement, comme OptiFine).
- **Recherche rapide (Ctrl+K)** : pages, instances et actions (lancer Minecraft, compte, dossier de l'instance…) en tapant quelques lettres.
- **Mods, resource packs et shaders** : sources Modrinth + CurseForge, tri, recherche par URL, fiche détaillée, vérification de compatibilité, installation de plusieurs éléments à la fois, défilement infini.
- **Mods sans version compatible** : ils sont désactivés automatiquement, le launcher t'en avertit et propose de chercher des mods similaires sur Modrinth.
- **SolvarixSync seulement avec Solvarix** : le mod n'est présent que pendant une partie lancée depuis le launcher, puis retiré (aucune erreur dans les autres launchers).
- **Hébergement de serveur** : mode de jeu, difficulté, message du jour, PvP, comptes officiels, liste blanche, panneau Réglages, « Jouer dessus » et « Inviter des amis » (UPnP, CGNAT).
- **Pages alignées sur le launcher Python** : Boost FPS, Mondes, Captures (agrandir, copier, supprimer), Statistiques (barres par instance), Pour toi (questionnaire complet), Assistant IA (clé API, « Enregistrer et tester »).
- **Police Minecraft complète** : 64 caractères ajoutés (é è ê ë à â ä î ï ô ö ù û ü ç ÿ ñ ã õ á í ó ú, majuscules accentuées, œ Œ, « » … € → ← ✓ × ° • · – —), dessinés pixel par pixel sur la grille de la police ; plus aucun accent ne retombe sur une police système.
- **Cadres façon Minecraft** : panneaux et cartes à bord noir et biseau, fond de pierre pixelisé, ombres de texte sur les titres.
- **Finitions visuelles** : halo animé sur JOUER, indicateur de menu animé, cartes et panneaux en cascade, notifications qui glissent, focus lumineux, filet d'accent sous les titres (désactivé si les animations sont réduites).
- **Docteur automatique** : après un plantage de Minecraft, le launcher analyse la partie et affiche le problème principal ; un clic ouvre le Docteur avec la solution.
- **Importer depuis Minecraft Launcher** : bouton dans Instances, reprend les profils vanilla/Fabric/Forge/NeoForge de launcher_profiles.json.
- **Serveur MCP intégré** : solvarix.exe --mcp permet à Claude desktop, Codex, Gemini CLI, Cursor ou Windsurf de piloter le launcher (installer/vérifier des mods...).

- **SolvarixSync (version Rust)** : le module compagnon est installé automatiquement dans les instances Fabric, Quilt, Legacy Fabric, Forge et NeoForge ; le launcher ouvre un serveur local (127.0.0.1, propriété JVM `solvarix.sync.port`), reçoit hello / ready N / bye (état « Minecraft prêt – N mods ») et peut envoyer msg / reload au jeu (Minecraft 26.x). Désactivable avec l'option `sync`.

## 4.1.0 beta

- **Actualités complètes** : plus de limite sur le nombre d'actualités affichées.
- **Mise à jour du launcher** : galerie d'images, capes, skin, journal des nouveautés.

## 4.0.0 beta

- **Réécriture en Rust (Tauri)** : le launcher repart sur une base Rust, avec migration automatique du dossier de données SolarLauncher vers SolvarixLauncher au premier lancement.
- **Renommage Solar → Solvarix** : dossier, identifiant, textes affichés et générés.
- **Créateur de mods** : générateur de mods (blocs, effets, textures, modèles) et éditeurs intégrés.
- **Assistant IA** : discute, crée des mods, resource packs et shaders, et les publie sur Modrinth ou CurseForge.
- **Interface carrée** (plus d'arrondis) et détection automatique du dossier .minecraft.
- **Skin et avatar** : import Microsoft corrigé, avatar = tête du skin, skin actif présélectionné.
- **Mods de l'équipe** : liste automatique des mods du compte CurseForge de Bartaci (bouton dans l'onglet Mods).
- **Actualités et Mondes** : images relatives du cache rendues absolues, mise en page des mondes et messages vides (Skins, Capes).
- **Installateur Windows (NSIS)** avec l'icône du launcher ; vérifications automatiques sur Windows, Linux et macOS.

## 1.3.5

- **Nouvelle catégorie « ⭐ Mods faits par l'équipe »** dans l'onglet Mods : les 14 mods de Bartaci (Villageria, Tempest Skies, Walk To Generate, Manhunt Bot, Companion AI...) sont mis en avant avec leurs téléchargements CurseForge et s'installent en un clic.

## 1.3.4

- **Interface mieux rangée** : la barre d'onglets de Minecraft ne garde que l'essentiel (Jouer, Configurations, Mods, Resource packs, Shaders, Skins). Serveurs, Mondes, Captures, Statistiques, Pour toi et Notes de mise à jour passent dans le menu **Plus**, comme À propos et Partage dans les Paramètres.
- **Page Jouer** : plus de doublon, l'actualité du grand bandeau n'est plus répétée dans la rangée du bas.

## 1.3.3

- **Défilement fluide à la molette** (Windows, macOS et Linux) : les listes (mods, packs...) défilent au pixel, sans sauter de dizaines de lignes.
- **Mode performance et Ollama** : meilleure prise en charge de macOS et Linux.
- Correctifs divers et icône mise à jour.

## 1.3.2

- **Mode développeur** (Paramètres > Général) : désactivé par défaut, il cache Console, Assistant IA, Créateur de mods et Performances. Il suffit de le cocher pour les afficher, sans relancer.

## 1.3.1

- **Boutons et cartes comme sur le site** : degrade aux couleurs de ton theme, relief carre clair/sombre, boutons secondaires gris, menu et onglets actifs en degrade.

## 1.3.0

- **Tout carré, comme dans Minecraft** : plus aucun coin arrondi ni cercle dans le launcher (boutons, cartes, menus, champs, barres, avatars, pastilles, curseurs, fenêtre de démarrage).  
- **Site** : même style carré, il s'adapte maintenant à tous les écrans (téléphone, tablette, PC, grand écran) et l'aperçu du launcher a été retiré.

## 1.2.1

- **Texte jamais coupé** : quand une police est trop grande pour la place disponible (gros réglage de taille du texte, petite fenêtre, langue plus longue), elle est maintenant réduite automatiquement pour que tout reste lisible.
- **Site** : nouveau thème vert et gris.

## 1.2.0

- **Capes personnalisées** : importe ta propre cape (.png) depuis la page Skins. Elle marche sur toutes les versions de Minecraft, même futures, sans mod à installer : le jeu est lancé avec authlib-injector et un petit serveur local qui ajoute ta cape à ton profil (visible par toi seulement). Compte Microsoft requis.

## 1.1.3

- **Capes** : tes capes sont maintenant chargées automatiquement (avant, la liste restait sur « Aucune cape » tant qu'on n'avait pas cliqué sur Actualiser), la cape active est sélectionnée et un aperçu s'affiche.

## 1.1.2

- **Avatar** : la tête du skin est un carré aux coins arrondis (et non plus un rond).
- **Installateur** : nouvelle option « Placer SolvarixLauncher sur le bureau », cochée par défaut.

## 1.1.1

- **Fluidité** : le bandeau d'accueil est beaucoup moins gourmand (dégradés mis en cache), les fonds animés ralentissent automatiquement quand l'interface peine, la surveillance de Paladium ne fige plus le démarrage, et les blocages sont notés dans freeze.log pour pouvoir les corriger.
- **Avatar** : la tête du skin est maintenant bien ronde (plus de coins carrés qui dépassent).

## 1.1.0

- **Animations** : défilement fluide à la molette, lueur douce au survol des boutons, fondu à l'ouverture de la fenêtre et des boîtes de dialogue, apparition en cascade des blocs à chaque changement de page, barres de progression qui glissent au lieu de sauter.

## 1.0.0

- **Version 1.0** : le launcher est terminé, ce n'est plus une bêta. La numérotation repart de 1.0.0 : petit correctif +0.0.01 (1.0.01), modification normale +0.0.1 (1.0.1), grosse modification +0.1 (1.1.0), énorme modification +1 (2.0.0). Le centième n'est affiché que s'il n'est pas nul.
- **Compte** : le panneau du compte s'ouvre à côté du bouton (en bas à gauche) au lieu d'être collé en haut de la fenêtre.
- **Mises à jour** : les anciennes versions (2.x et 3.x) proposent bien la 1.0.00 comme mise à jour.

## 3.4.1 beta

- **Site** : les captures montrent maintenant les actualités et les nouveautés comme dans l'application, en français, avec un compte anonyme (Player).
- **Paramètres** : les options longues passent à la ligne au lieu d'être coupées, plus de défilement horizontal dans Général.

## 3.4.0 beta

- **Installateur Windows** : l'icône SolvarixLauncher est maintenant créée automatiquement sur le bureau à l'installation (plus besoin de cocher la case).
- **Site** : Linux est proposé en x86_64 (.tar.gz) et amd64 (.deb) ; Windows propose uniquement l'installateur (.exe).
- **Site** : la barre d'onglets des captures ne coupe plus le premier onglet et centre l'onglet choisi.

## 3.3.9 beta

- **Thème** : l'habillage « Bloc » suit maintenant la couleur d'accent choisie dans les paramètres (violet, gris graphite...) au lieu de rester vert.
- **Actualités** : la grille s'adapte à la largeur de la fenêtre (plus de colonne coupée ni de défilement horizontal).
- **Nouveau logo** : emblème solaire pixelisé cosmique (fenêtre, barre latérale, icône de l'application, site).
- **Nouveautés** : accents corrigés dans l'historique des versions.
- **Linux** : le site propose les deux fichiers 64 bits, l'archive x86_64 (.tar.gz) et le paquet amd64 (.deb).
- **Windows, Linux, macOS** : versions compilées automatiquement pour les trois systèmes.

## 3.3.8 beta

- **Nouveau nom** : SolarLauncher devient **SolvarixLauncher** (launcher, site, GitHub, exécutable, installateur). Tes données et instances sont migrées automatiquement vers le dossier SolvarixLauncher.

## 3.3.7 beta

- **Interface** : Skins, Boost FPS et la barre de jeu ne débordent plus ; libellés raccourcis là où le texte était coupé.

## 3.3.6 beta

- **Correctif démarrage** : le launcher pouvait rester bloqué sur « Chargement... » (étape de démarrage relancée pendant la fenêtre de mise à jour).
- **Import des skins** : seulement les 40 skins les plus récents du cache de Minecraft (au lieu de tout le cache).

## 3.3.5 beta

- **Import depuis le Minecraft Launcher** : profils (instances), skins en cache et skin du compte.
- **Capes** : affichage et activation des capes possédées par le compte Mojang.
- **Habillage « Bloc »** : style pixel sur tout le launcher (coins carrés, boutons verts).
- **Serveurs** : bouton Paladium dans « Mes serveurs ».
- **Retrait** de la fenêtre d'accueil.
- **Nouveau logo** (soleil sur fond indigo).

## 3.3.4 beta

- **Programme d'installation Windows** : `SolvarixLauncher-setup-windows-….exe` (raccourcis, désinstallation).
- **Paquet Linux .deb** : `SolvarixLauncher-linux-amd64-….deb` (Debian / Ubuntu).
- **Correctif** : le launcher ne démarrait pas dans l'exe compilé (modules chargés par nom non inclus).

## 3.3.3 beta

- **Mise à jour automatique** : au démarrage, le launcher vérifie s'il existe une version plus récente et propose de la télécharger et de l'installer pendant l'écran de chargement.
- **Site de téléchargement** : page publique avec la dernière version pour Windows, Linux et macOS, mise à jour toute seule à chaque nouvelle release.

## 3.3.2 beta

- **SolvarixSync sur Forge et NeoForge** : modules installés automatiquement pour Forge (anciennes versions et modernes) et NeoForge. SolvarixSync couvre maintenant tous les loaders du launcher.

## 3.3.1 beta

- **SolvarixSync sur toutes les versions** : un module universel (Java 8, sans code Minecraft) est installé automatiquement sur toutes les versions de Minecraft en Fabric, Quilt et Legacy Fabric ; la version complète (messages dans le chat) reste pour Fabric 26.x. Forge et NeoForge viendront ensuite.

## 3.3.0 beta

- **SolvarixSync, mod compagnon obligatoire** : installé automatiquement dans chaque instance Fabric (26.x). Il relie le launcher à Minecraft en direct : le launcher sait quand le jeu est prêt (nombre de mods réellement chargés) et t'écrit les mises à jour de mods directement dans le chat du jeu.
- **Mode développeur** : modifie le code Java d'un mod du Créateur pendant que Minecraft tourne : compilation rapide (quelques secondes, sans refaire le .jar) puis mise à jour dans le jeu sans redémarrer. Désactivable avec `dev_mode: false` ; SolvarixSync avec `sync: false` dans config.json.

## 3.2.0 beta

- **Rechargement à chaud des mods** : quand tu modifies un mod pendant que Minecraft tourne, les changements de code sont appliqués directement dans le jeu, sans le relancer. Ajouter/retirer des classes, méthodes ou un nouveau mod demande toujours un redémarrage (limite de Java) ; les textures/langues/recettes d'un mod installé demandent de redémarrer. Désactivable avec `hot_reload: false` dans config.json.

## 3.1.0 beta

- **Th?me ? Graphite ?** : base grise neutre, seul l'accent est color?, fond ? grille, panneaux de verre et coins d'images arrondis.
- **Navigation ? gauche** : la barre du haut devient une colonne lat?rale (ic?nes seules sur petites fen?tres), onglets en pilules pleines, titres de page et grille d'actus mieux r?partis.
- **Panneau de compte** : s'ouvre ? c?t? du bouton quand celui-ci est en bas de la fen?tre.

## 3.0.0 beta

- **Nouveau design « Nova » (refonte complète)** : interface en verre sombre, fond vivant (orbes de lumière qui dérivent + constellation de particules), icônes vectorielles à dégradé, onglets en pilules, bouton JOUER en dégradé violet → cyan avec reflet animé et halo, bandeau d'accueil et carte promo refaits, écran de démarrage redessiné. Thème par défaut : Nova (violet) ; les autres couleurs restent disponibles dans les Paramètres.

## 2.18.2 beta

- **Édition Fuze III** : écran de bienvenue personnalisé, Paladium mis en avant dans l'onglet « Serveur moddé » (installation en un clic, launcher officiel intégré, mises à jour détectées).

## 2.18.1 beta

- **La section Paladium devient ? Serveur moddé ?** : Paladium est proposé par défaut (installation en un clic), et tu peux ajouter tes propres serveurs moddés (nom + launcher .exe) avec ? Ajouter un serveur ?. Chaque launcher s'ouvre dans Solvarix.

## 2.18.0 beta

- **Section Paladium** dans la barre lat?rale, sous Minecraft : Java Edition. Si Paladium n'est pas install?, le launcher propose de l'installer en un clic (t?l?chargement du launcher officiel puis installation), puis l'ouvre directement dans Solvarix. Le jeu est mis ? jour par ce launcher, et Solvarix signale toute mise ? jour d?tect?e.
- Serveurs modd?s : la carte Paladium renvoie vers cette section.

## 2.17.0 beta

- **Serveurs moddés sans IP** : nouvel onglet « Serveurs moddés » dans Serveurs. Cherche un pack de serveur (Modrinth) ou importe son fichier .mrpack : le launcher crée l'instance avec le bon loader et la bonne version, télécharge et vérifie les mods, lit l'adresse du serveur dans le pack et s'y connecte tout seul au lancement. Tu n'as jamais l'IP à taper.
- **Serveurs avec leur propre launcher** (ex : Paladium) : ils n'ont pas d'adresse publique et leurs mods sont privés ; le launcher l'explique et ouvre leur page officielle.
- Sécurité : téléchargements limités aux hôtes autorisés, sommes de contrôle vérifiées, chemins hostiles dans un pack ignorés.


## 2.16.0 beta

- **Design « Aurora Glass »** : toute l'interface passe en verre dégradé (barre latérale, barre du bas, cartes, boutons, champs) avec bordures lumineuses qui s'allument au survol.
- **Fond aurore animé** : halos de lumière doux derrière l'interface et petites étoiles pixel qui scintillent (presque aucun coût processeur, en pause quand le launcher n'est pas au premier plan).
- **Bouton JOUER** plus doré et plus lumineux, avec un halo qui respire.
- **Thèmes de couleur** : le nouveau design suit les 8 thèmes (Océan, Émeraude, Violet, Rose, Rouge, Cyan, Citron vert, Personnalisé), y compris les surfaces translucides.
- Onglets, menus, listes, barres de progression et curseurs refaits dans le même style ; toujours adapté aux petites fenêtres.

## 2.15.0 beta

- **Nouveau logo** : un soleil de cristal orange et rose, utilisé pour l'icône de l'application (multi-tailles 16 à 256 px), l'écran de démarrage et la barre latérale.
- **Habillage premium** : coins arrondis, dégradés, survols plus doux, cases à cocher et barres de défilement fines, halo qui respire autour du bouton JOUER, barre de titre Windows sombre.
- **Bandeau d'accueil** : le logo Minecraft se centre désormais à gauche de la carte d'actualité au lieu de passer dessous.

## 2.14.0 beta

- **Windows, Linux et macOS** : le launcher se compile maintenant sur les trois systèmes (build.sh, requirements.txt et workflow GitHub Actions « Build » qui produit les 3 versions). Dossier .minecraft, mémoire, ouverture de fichiers et Java adaptés à chaque système. Restent propres à Windows : Bedrock, boost d'alimentation, raccourcis bureau, installation auto d'Ollama et du JDK (Linux/macOS : installer Java soi-même).

## 2.13.1 beta

- **Économie de RAM** : quand le launcher n'est plus au premier plan (réduit ou autre fenêtre active), sa mémoire est libérée vers le SSD (fichier d'échange) après 3 s ; elle revient en RAM dès qu'il repasse au premier plan.

## 2.13.0 beta

- **Créateur de mods : Fabric et Forge 1.19.4** : compilation vérifiée et serveur testé (le mod se charge sans erreur).
- **Créateur de mods : 1.20.5 et 1.20.6** (Fabric 1.20.5 / 1.20.6, Forge 1.20.6, NeoForge 1.20.6) : compilation vérifiée sur Fabric 1.20.5 / 1.20.6, Forge 1.20.6 et NeoForge 1.20.6. Pas de Forge pour 1.20.5.
- **Créateur de mods : Fabric et Forge 1.20.2 à 1.20.4** : compilation vérifiée (Fabric 1.20.2, 1.20.3, 1.20.4 ; Forge 1.20.2, 1.20.4), serveur Forge 1.20.4 testé. **Correction importante** : sur Forge, l'identifiant du mod n'était pas écrit dans gradle.properties, le mod généré s'appelait « examplemod » et ne pouvait pas se charger (corrigé pour toutes les versions Forge).
- **Créateur de mods : Forge 1.21.3 à 1.21.11** : compilation vérifiée sur 1.21.4, 1.21.5, 1.21.8 et 1.21.11 (mêmes limites que Fabric ; pas de Forge pour 1.21.2).
- **Créateur de mods : NeoForge 1.21.2 à 1.21.11** : compilation vérifiée sur 1.21.2, 1.21.4, 1.21.5, 1.21.6, 1.21.8 et 1.21.11 (mêmes limites que Fabric).
- **Créateur de mods : Fabric 1.21.2 à 1.21.11** (en plus de 26.x, 1.21 - 1.21.1 et 1.20 - 1.20.1). Compilation vérifiée sur 1.21.2, 1.21.4, 1.21.5, 1.21.6, 1.21.8, 1.21.10 et 1.21.11 ; démarrage d'un serveur testé sur 1.21.4. Sur ces versions : pas d'armures ni de mobs, blocs pleins à la place des formes, houe sans labour.
- **Éditeur de textures intégré au créateur de mods** : sur chaque objet, bloc et outil, le bouton « 🎨 Dessiner ma texture » ouvre un vrai éditeur pixel-art (crayon, gomme, pot de peinture, pipette, ligne, rectangle, symétrie, opacité, palette, 16/32/64 px, grain, miroir/rotation, aperçu en pavage, import et export PNG). Un bloc peut avoir une texture différente pour le dessus et le dessous.
- **Beaucoup plus de blocs** : formes dalle, escalier, mur, barrière, vitre transparente, vitre fine, pilier (comme une bûche) et tapis. Case « créer aussi » : un bloc plein génère sa dalle, son escalier, son mur et sa barrière avec leurs recettes d'établi.
- **6 nouveaux aspects automatiques** : planches, pavés, verre, métal, cristal, grain. Limite relevée à 100 blocs et 100 objets par mod.
- **Thèmes de couleur** : Paramètres → Général → « Thème de couleur ». Solaire (orange), Océan, Émeraude, Violet, Rose, Rouge, Cyan, Citron vert, ou n'importe quelle couleur de ton choix. L'accent change partout (bouton Jouer, barres, survols, ancien orange compris).
- **Taille du texte réglable** (Petit, Normal, Grand, Très grand), pratique sur petit écran ou grand moniteur.
- **Sauvegarde automatique des mondes** avant de lancer le jeu : une copie zippée seulement si un monde a changé depuis la dernière, les 5 dernières sont gardées (dossier des sauvegardes → auto). Désactivable dans Paramètres ; ignorée au-delà de 3 Go.
- **Journal d'erreurs** : si le launcher rencontre une erreur interne, elle est notée dans `launcher_errors.log` (dossier du launcher) au lieu de disparaître en silence.
- Les formes de blocs sont générées pour Minecraft 26.x (Fabric, Forge, NeoForge) ; sur les versions plus anciennes elles deviennent des blocs pleins.

## 2.12.0 beta

- **L'IA dessine ses propres textures et modèles 3D** : plus de formes toutes faites. Pour chaque objet, bloc ou outil, l'IA invente sa texture pixel-art 16x16 ; pour une lampe, une table, une statue, un cristal ou un trophée, elle construit aussi un vrai modèle 3D avec des boîtes colorées.
- **Une compétence « dessiner un modèle »** a été ajoutée à la base de connaissances de l'IA : format des textures et des modèles, méthode (silhouette, contour, lumière en haut à gauche), exemples (gemme, lampe, table) et quand utiliser quoi.
- **Case « L'IA dessine ses textures et modèles 3D »** dans l'Assistant IA (activée par défaut ; décoche-la pour une création plus rapide).
- Dans le créateur de blocs, les mods de l'IA gardent leur apparence ; un bouton permet de revenir à l'apparence automatique.

## 2.11.0 beta

- **Créateur de mods à la main, vraiment comme Scratch** : nouvelle page « Créateur de mods ». Colonne de catégories colorées à gauche, palette de blocs, et zone de travail à points : glisse un bloc (objet, bloc, outil, armure, recette, commande) dans la zone, puis glisse des blocs d'action (soigner, effet, donner, enflammer la cible…) dans les « 🎩 quand… ». Glisse un bloc sur la palette pour le supprimer ; un simple clic sur un bloc l'ajoute aussi. Les textures sont dessinées toutes seules à partir d'une couleur.
- **Reprendre un mod fait par l'IA** : tous tes mods créés par l'IA apparaissent dans la page, avec « Modifier en blocs » pour les améliorer.
- **Mode Java** : « Passer au code Java » ouvre le vrai code du mod (coloration, erreurs cliquables) pour tout personnaliser. « Revenir au code généré » restaure l'original.
- **Compiler et installer** en un clic dans ton instance ; une copie de ton code Java est gardée si tu repasses par les blocs.


## 2.10.2 beta

- **Legacy Fabric corrigé** : l'installation plantait (bibliothèque LWJGL « natives » jamais téléchargée). Elle est maintenant récupérée automatiquement ; testé en vrai sur 1.8.9, 1.12.2 et 1.13.2.
- **OptiFine** : lancement testé sur 1.8.9, 1.12.2, 1.20.1 et 1.21.1. Si une version n'a pas d'OptiFine stable, le message indique la version la plus récente prise en charge.
- Téléchargements plus fiables (réessais automatiques, fichiers vides ou coupés refaits) et filtre NeoForge nettoyé.

## 2.10.1 beta

- **Nouvelle instance** : quand tu choisis un loader (Fabric, Quilt, Forge, NeoForge, Legacy Fabric, OptiFine), la liste ne montre que les versions de Minecraft réellement disponibles pour ce loader. La version choisie est conservée si elle existe encore, un message l'indique s'il n'y en a aucune, et la fenêtre s'adapte aux petits écrans.

## 2.10.0 beta

- **NeoForge** : tu peux maintenant créer des instances NeoForge (Minecraft 1.20.1 et 1.20.2 → dernières versions). Le launcher choisit la dernière version stable, installe Minecraft + NeoForge automatiquement et filtre les mods Modrinth/CurseForge pour NeoForge.

## 2.9.2 beta

- **Création de mod bien plus rapide** : un mod complet (minerai, outils, armure, nourriture, commande) est prêt en environ 4 minutes au lieu de plus de 15 sur un PC sans carte graphique.
- **Recettes corrigées automatiquement** : les recettes inventées par l'IA sont retirées, et chaque outil ou aliment sans recette en reçoit une logique.
- **Moins d'ajouts non demandés** : si tu demandes une épée et une pioche, tu n'obtiens plus pelle, hache et houe en plus, et une gemme n'est plus mangeable par erreur.
- **Vérification plus fiable** : l'IA ne réclame plus des fonctions pour de simples outils ou armures, ce qui évitait un tour d'IA de plusieurs minutes.
- **Mémoire libérée** : les autres modèles d'IA sont déchargés automatiquement pour que le PC ne ralentisse pas. Un journal des appels IA est écrit dans `solvarix_ai.log`.

## 2.9.1 beta

- **Suivi de l'IA toutes les 30 secondes** : pendant qu'elle crée un mod, un resource pack ou un shader, le launcher affiche où elle en est (chargement, réflexion, écriture, vitesse) et te prévient clairement si elle semble bloquée.
- **Plus d'attente infinie** : si l'IA ne répond plus, une erreur claire s'affiche au lieu d'attendre des dizaines de minutes. Le modèle reste en mémoire 30 min pour répondre plus vite.
- **IA plus experte** : base de connaissances mods / resource packs / shaders (58 fiches + plan de création de A à Z).

## 2.9.0 beta

- **Niveau de réflexion de l'IA** : dans l'Assistant, choisis Rapide, Équilibré, Profond ou Maximum. Plus c'est profond, meilleur est le mod (mais plus long). Les niveaux trop lourds pour ton PC sont grisés.
- **IA mieux formée** : elle respecte le nom exact de tes commandes, donne toujours une façon d'obtenir chaque objet et revérifie sa liste avant de répondre.
- **Meilleur modèle selon ta RAM** : le launcher télécharge Qwen3 (1.7B à 32B) adapté à ton PC.
## 2.8.0 beta

- **Armures dans le créateur de mod** : demande une armure (casque, plastron, jambières, bottes) et elle est vraiment portable, craftable et réparable.
- **Vérification plus fiable** : le nom exact de ta commande (ex. `/soin`) est respecté, et ce que l'IA a déjà déclaré impossible (ex. un dragon) n'est plus redemandé en boucle (création bien plus rapide).

## 2.7.3 beta

- **Plus de commandes en trop** : le créateur de mod n'ajoute plus tout seul des commandes que tu n'as pas demandées (comme `/invincible` ou `/fly`). Quand tu modifies un mod existant, tes commandes sont toujours gardées.

## 2.7.2 beta

- **Le créateur de mod ne fait plus semblant** : si tu demandes un mob, une dimension, une armure ou une interface, le créateur te le dit clairement dans « Non géré » (dans ta langue). Avant, l'IA pouvait créer un simple objet « armure » sans rien dire ; il est maintenant retiré du mod.

## 2.7.1 beta

- **Assistant IA traduit à 100 %** : les boutons « Non merci » et le message affiché après la suppression d'un mod s'affichent maintenant en anglais, espagnol, allemand et portugais (ils restaient en français).
- **Fermeture plus propre** : la mise en page des boutons de l'Assistant ne peut plus afficher d'erreur interne en fermant la fenêtre.

## 2.7.0 beta

- **Les mods ont enfin de vraies fonctions** : une commande `/invincible` te rend vraiment invincible, `/vol` te fait voler, une épée de feu enflamme vraiment l'ennemi, un bloc de soin soigne quand on marche dessus... Avant, le mod n'avait que le « visuel » (le nom de la commande). Maintenant le launcher écrit le vrai code (commandes, clic droit, coup, consommation, clic sur un bloc, marche sur un bloc) et vérifie après coup que **tout ce que tu as demandé** est réellement codé ; sinon il force l'IA à le faire, et te dit honnêtement ce qui reste impossible.
- **Le créateur de mod est maintenant dans « Assistant IA »** : tu peux simplement discuter avec l'IA, ou lui demander directement de créer un mod, un resource pack ou un shader (le mode « Auto » comprend ta phrase).
- **Resource packs et shaders par l'IA** : décris l'ambiance (« couleurs pastel », « style rétro », « look cinéma ») et l'IA retouche les textures ou écrit un shader, installés dans ton instance.
- **Publication Modrinth / CurseForge** : quand un mod est prêt, l'IA te dit si ça vaut le coup de le publier. Si tu veux, elle trouve un **titre qui n'existe pas encore** (vérifié sur les sites), écrit le **summary, la description et le changelog en anglais** et prépare un dossier prêt à envoyer (.jar, textes, icône). S'il manque quelque chose, dis-le simplement (« change le titre », « ajoute /vol dans la description »).
- **Historique des discussions** : une conversation par mod / resource pack / shader. Tu peux changer de mod et retrouver sa conversation, et même reconstruire un mod supprimé.

## 2.6.1 beta

- **Correction : la création d'un nouveau mod se terminait par une erreur** (« 'spec' ») alors que la compilation avait réussi, donc le mod n'était pas installé. C'est réparé.
- **Fini les mods vides** : si ton idée est impossible (par exemple invoquer un joueur), l'IA doit maintenant créer au moins un objet, un bloc ou un outil qui s'en approche, et lister ce qui n'est pas géré. Une simple commande ne suffit plus.

## 2.6.0 beta

- **Le créateur de mod corrige tout seul ses erreurs** : si la compilation échoue, le launcher lit les erreurs, demande à l'IA de corriger le mod, puis (si besoin) retire les éléments qui posent problème et recompile, jusqu'à 3 essais. Tu obtiens toujours ton mod, et le journal te dit ce qui a été corrigé ou retiré.
- **L'IA est mieux formée** : elle connaît maintenant exactement ce que le créateur sait faire (objets, blocs, outils, recettes, commandes), les règles à respecter (identifiants, couleurs, recettes, objets Minecraft existants) et comment corriger une erreur de compilation.
- **Plus d'honnêteté** : si tu demandes quelque chose que le créateur ne sait pas faire (mobs, joueurs invoqués, dimensions, armures...), l'IA construit ce qui est possible autour de ton idée et te liste ce qui n'est pas géré, au lieu de faire semblant.
- Le journal complet d'une compilation ratée est gardé dans le dossier du projet (build_error.log).

## 2.5.2 beta

- **Le launcher s'adapte aux petits écrans** (portables, tablettes, fenêtre réduite) : la fenêtre peut maintenant être beaucoup plus petite (avant, elle ne pouvait pas descendre sous 1338×733). Les pages défilent au lieu de forcer la taille.
- La barre latérale ne garde que les icônes quand la fenêtre est étroite, la barre du bas (instance / JOUER) se compacte et les actualités n'affichent que les cartes qui tiennent.
- Le bouton « ⋮ » ne recouvre plus « JOUER » en fenêtre étroite, et le texte du bouton JOUER se réduit pour rester lisible. La taille minimale de la fenêtre est de 460×480.

## 2.5.1 beta

- **Créateur de mod adapté à tous les écrans** : les boutons passent à la ligne et les champs s'ajustent quand la fenêtre est petite (portable, petit écran, fenêtre réduite).
- Vérifié de bout en bout : le mod généré se compile et se charge sur un serveur Fabric 26.2 (Forge testé aussi).

## 2.5.0 beta

- **Créateur de mod avec une IA** (nouvel onglet) : tu décris le mod que tu veux (objets, blocs, minerais, outils, recettes, commandes...) et l'IA locale le conçoit. Le launcher génère les textures, compile le mod avec le bon loader (Fabric, Quilt ou Forge) et la bonne version de Minecraft (26.x), et l'installe dans ton instance. Tu peux ensuite lui demander de modifier ou d'ajouter des choses. L'IA locale (gratuite, sur ton PC) est installée automatiquement si besoin.
- **Mise à jour du mod quand tu changes de version** : si ton instance passe sur une autre version de Minecraft (ou un autre loader), le launcher te demande si tu veux mettre à jour tes mods créés. Si tu acceptes, il les recompile pour la nouvelle version et remplace l'ancien fichier.
- **« Pour toi » ne propose plus ce que tu as déjà** : les shaders, mods et resource packs que tu as déjà téléchargés sont reconnus (même si leur fichier a été renommé) et ne sont plus recommandés.

## 2.4.1 beta

- **Paramètres regroupés** : les sections Options, Boost FPS, Performances et Partage sont maintenant dans l'onglet Paramètres (à côté de Général, Comptes et À propos).

## 2.4.0 beta

- **Boost FPS** : un clic pour réduire le lag. Trois niveaux de réglages vidéo (Équilibré, Performance, Ultra boost) avec sauvegarde de ton options.txt (et bouton pour la restaurer), installation automatique des mods de performance Fabric (Sodium, Lithium, FerriteCore, Entity Culling, ImmediatelyFast, ModernFix), RAM et arguments Java optimisés, et mode Windows haute performance.
- **Pour toi** : un questionnaire (style de jeu, rendu préféré, priorité FPS ou beauté, fréquence, solo ou multi) et des recommandations de shaders, mods et resource packs adaptés à ton PC et à tes goûts, installables en un clic avec leurs dépendances (Iris est ajouté pour les shaders).
- **Assistant IA** : installe en un clic une IA locale (Ollama + un petit modèle choisi selon ta RAM). Elle tourne sur ton PC, gratuitement et sans envoyer tes données. Elle connaît ton profil, tes mods, tes shaders et tes dernières sessions de jeu (option « Apprendre de mes parties »), peut analyser tes préférences et répondre à tes questions.

## 2.3.2 beta

- **Correctif du bandeau d'accueil** : les images de gameplay de la galerie s'affichent maintenant bien (une erreur les faisait ignorer, et tes captures avec l'écran F3 apparaissaient à la place).

## 2.3.1 beta

- **Bandeau d'accueil plus beau** : il affiche maintenant de superbes images de gameplay (shaders, paysages, constructions) récupérées en ligne sur Modrinth, qui défilent en fondu. La galerie se met à jour automatiquement chaque jour. Tes propres captures (avec l'écran F3) ne sont plus utilisées que s'il n'y a aucune image.

## 2.3.0 beta

- **Nouvelle section Options** : règle sans lancer le jeu les options vidéo les plus utiles (distance d'affichage et de simulation, FPS max, échelle de l'interface, luminosité, plein écran, VSync...). Elles sont écrites dans le options.txt de l'instance.
- **Nouvelle section Partage** : exporte ton instance (mods, configurations, resource packs, shaders, et mondes si tu veux) dans un .zip à donner à un ami, importe l'instance d'un autre joueur en un clic (le launcher installe la bonne version au premier lancement), ou duplique une instance pour tester des mods sans rien risquer.
- Les nouvelles sections sont accessibles avec le slider horizontal des onglets.

## 2.2.0 beta

- **Onglets défilants avec slider horizontal** : quand il y a trop de sections pour la largeur de la fenêtre, un slider orange apparaît sous les onglets. Tu peux le glisser, utiliser la molette de la souris sur la barre, et l'onglet sélectionné se place toujours à l'écran.
- **Nouvelle section Mondes** : la liste des mondes de l'instance (icône, taille, dernière partie), avec Sauvegarder, Restaurer (en copie, ton monde actuel n'est jamais écrasé), Dupliquer, Supprimer (une sauvegarde est faite juste avant) et Importer un monde depuis un .zip.
- **Nouvelle section Captures** : une galerie de toutes tes captures d'écran avec miniatures, visionneuse plein écran (flèches pour parcourir), copie dans le presse-papiers, affichage dans le dossier et suppression.
- **Nouvelle section Performances** : l'analyse de ton PC (mémoire, processeur, disque) et de ton instance (nombre de mods, shaders), la RAM recommandée, des réglages JVM optimisés (G1GC) appliqués en un clic, le nettoyage des anciens journaux et rapports de crash, et un raccourci Bureau pour lancer une instance directement (Solvarix.exe --play « Nom »).

## 2.1.1 beta

- La section **Héberger** est maintenant dans l'onglet **Serveurs** : deux sections côte à côte, « Mes serveurs » (liste en direct avec ping) et « Héberger mon serveur » (création et gestion d'un serveur sur ton PC). L'onglet Héberger séparé a disparu.

## 2.1.0 beta

- **Nouvel onglet Héberger** (Minecraft: Java Edition) : crée un serveur Minecraft qui tourne sur ton PC. Choisis le type (Vanilla officiel, Paper ou Fabric), la version, la RAM, le port, le mode de jeu, la difficulté, la liste blanche... Le launcher télécharge le serveur, installe Java tout seul et accepte l'EULA une fois que tu l'as cochée.
- Démarrer / arrêter en un clic (arrêt propre, y compris quand tu fermes le launcher), console en direct avec champ de commandes, liste des joueurs connectés, durée de fonctionnement, notification quand le serveur est prêt ou quand un joueur arrive.
- **Inviter des amis** : adresse sur ton réseau et adresse Internet avec bouton Copier, ouverture automatique du port sur ta box (UPnP, refermé à l'arrêt), autorisation du pare-feu Windows en un clic, avertissement si ta connexion est en CGNAT.
- Bouton « Jouer dessus » (lance Minecraft directement sur ton serveur), sauvegarde du monde en .zip, ouverture du dossier, et commandes Ctrl+K pour démarrer / arrêter un serveur.

## 2.0.0 beta

- **Docteur Solvarix** : quand Minecraft plante, le launcher lit tout seul la console, le crash-report et le fichier hs_err, puis t'explique la cause en clair avec des correctifs en un clic : passer la RAM au bon niveau, désactiver le mod coupable, installer la dépendance manquante, se reconnecter, ouvrir les shaders... Un bouton copie un rapport prêt à partager (tes jetons de connexion sont retirés). Aussi disponible à tout moment avec Ctrl+K « Diagnostiquer le dernier lancement ».
- **Nouvel onglet Serveurs** : ajoute tes serveurs, le launcher les vérifie en direct (joueurs connectés, latence colorée, icône et message du jour, actualisation toutes les 45 s) et le bouton Rejoindre lance Minecraft directement dessus. Ils sont aussi dans Ctrl+K (« Rejoindre ... »).
- **Rang solaire** (onglet Statistiques) : un niveau qui monte avec ton temps de jeu, un anneau d'XP animé, ta série de jours consécutifs et 10 succès à débloquer, avec une notification quand tu en débloques un ou que tu changes de niveau.

## 1.9.0 beta

- **Nouvel onglet Statistiques** (Minecraft: Java Edition) : ton temps de jeu total, ton nombre de sessions, ton nombre d'instances et ton instance la plus jouée, avec un classement en barres animées par instance. Les barres se remplissent l'une après l'autre, les temps montent en compteur et la barre sous la souris s'illumine.
- Le launcher retient maintenant le nombre de sessions et la date de la dernière partie de chaque instance (affichés sous son nom).
- L'onglet est aussi trouvable avec la recherche rapide (Ctrl+K).

## 1.8.0 beta

- **Recherche rapide (Ctrl+K)** : une barre qui descend au centre de la fenêtre et te laisse tout atteindre au clavier. Tape quelques lettres pour trouver une page ou un onglet (Mods, Skins, Console, Comptes...), changer d'instance, lancer Minecraft, ouvrir ton compte, ouvrir le dossier de l'instance, te connecter avec Microsoft ou actualiser les données. Flèches pour choisir, Entrée pour valider, Échap pour fermer.
- **Notifications animées** : de petites bulles glissent depuis le bord droit, se rangent les unes sous les autres, restent en pause quand la souris passe dessus et se ferment d'un clic.
- **Récap de session** : quand tu quittes Minecraft, le launcher te dit combien de temps tu as joué pendant cette session et ton total sur l'instance. Un échec de lancement est aussi signalé par une notification.

## 1.7.1 beta

- **Notes de mise à jour** : la liste contient maintenant toutes les versions de Minecraft: Java Edition (plus de 900, des toutes premières versions de 2009 jusqu'aux derniers snapshots), classées de la plus récente à la plus ancienne. Quand Mojang n'a pas publié de notes pour une version, une fiche simple indique son type (version officielle, snapshot, bêta ou alpha).

## 1.7.0 beta

- **Panneau de compte coulissant** : un clic sur ton compte (en haut du menu) ouvre maintenant un panneau qui glisse sous le bouton, au lieu de t'envoyer dans les Paramètres. Un clic à côté ou la touche Échap le referme.
- Dans le panneau : avatar avec anneau lumineux animé, état connecté / hors-ligne, temps de jeu et nombre d'instances qui montent en compteur, connexion / changement de compte Microsoft, déconnexion avec confirmation, interrupteur du mode hors-ligne avec pseudo, raccourcis vers Mon skin et les Paramètres du compte.
- Nouvelles animations : flèche du compte qui pivote, éléments du panneau qui arrivent un par un, boutons avec reflet et barre d'accent au survol, interrupteur qui glisse, secousse si l'action est impossible, menu latéral qui apparaît en fondu au démarrage.

## 1.6.0 beta

- Nouveaux onglets **Resource packs** et **Shaders** dans Minecraft: Java Edition, sur le même modèle que Mods : recherche Modrinth + CurseForge (tri, défilement infini, fiche détaillée, installation par URL), liste des packs installés avec icônes, activer/désactiver, supprimer, ajouter un .zip, ouvrir le dossier et tout mettre à jour.
- L'onglet Mods ne s'occupe plus que des mods. Les nouveaux onglets s'adaptent à la largeur de la fenêtre (boutons sur plusieurs lignes, défilement vertical sur petits écrans).

## 1.5.3 beta

- Mods : correction de la détection des mods incompatibles (une contrainte comme « ~26.2 » était mal lue et laissait passer des mods qui faisaient planter Minecraft 26.3). Ils sont maintenant désactivés automatiquement.
- Mods : filet de sécurité — si Fabric signale encore des mods incompatibles au démarrage, le launcher les désactive et relance le jeu tout seul.
- Mods : la liste des mods désactivés automatiquement est maintenant commune à toutes les instances qui partagent le dossier mods. Quand tu changes d'instance, les mods compatibles avec la nouvelle version sont réactivés tout seuls et les autres désactivés.
- Au lancement, une fenêtre (adaptée à toutes les tailles d'écran) prévient que certains mods ne sont pas disponibles sur cette version de Minecraft et en affiche la liste.

## 1.5.1 beta

- Actualités : ajout des articles du blog Mojang de 2011 à 2016 (récupérés une seule fois via les archives Wayback Machine, liens vers l'archive), pour couvrir presque toute l'histoire de Minecraft.

## 1.5.0 beta

- Actualités : l'historique remonte maintenant aux tout débuts de Minecraft (articles minecraft.net depuis 2009), récupérés une seule fois en arrière-plan puis gardés en local. Les images des périodes anciennes se téléchargent à la demande et la liste s'affiche par lots pour rester fluide.

## 1.4.6 beta

- Actualités : l'historique remonte maintenant jusqu'à mars 2020 (début des actus du launcher), récupéré une seule fois via les archives Wayback Machine puis gardé en local. Les images anciennes sont aussi retrouvées dans l'archive si Mojang les a supprimées.

## 1.4.5 beta

- Actualités : la page affiche par défaut la dernière année glissante (le 19 octobre 2026 → du 19 octobre 2025 à aujourd'hui) ; la fenêtre avance toute seule chaque jour.
- Actualités : nouvelle barre « Période » (30 jours, 3/6 mois, 1/2 ans, tout, ou dates personnalisées, même au-delà d'un an).
- Actualités : récupération de tout l'historique disponible chez Mojang (2 flux) et archive locale cumulative qui conserve les anciennes actus ; actualisation automatique au démarrage et toutes les 24 h.

## 1.4.4 beta

- Quand Minecraft démarre, le launcher se ferme en arrière-plan ; quand tu quittes Minecraft, il se rouvre tout seul. L'ancien comportement reste possible dans Paramètres > Général (« Garder le Launcher ouvert durant l'exécution du jeu »).

## 1.4.3 beta

- Mods : l'installation ne prend que des fichiers faits pour la version de Minecraft ET le loader de ton instance (Modrinth et CurseForge filtrés strictement) ; message clair si rien ne convient.
- Mods : un lien .jar direct est vérifié après téléchargement et supprimé s'il n'est pas pour ta version ou ton loader.

## 1.4.2 beta

- Mods : « Voir en détail » télécharge toute la page du mod (texte et images de la description, captures) avant de l'afficher, pour une fiche complète comme sur le site.

## 1.4.1 beta

- Mods : le champ de recherche s'adapte au type choisi (mod, resource pack, shader) et la liste se met à jour quand tu changes de type.
- Mods : nouveau menu de tri : popularité (haute ou basse d'abord), date de mise à jour, date de création, dans les deux sens.

## 1.4 beta

- Connexion Microsoft : l'ancien ID d'application est remplacé partout par le bon ID Azure (anciens jetons effacés automatiquement, il suffit de se reconnecter une fois).
- Écran de chargement affiché immédiatement au lancement du .exe (avant le chargement du reste), progression fluide ; exe allégé (sans QtWebEngine), donc démarrage plus rapide.
- Mods : colle l'URL d'un mod (Modrinth, CurseForge ou lien .jar direct) dans la recherche puis Entrée : il est téléchargé et installé automatiquement, dépendances comprises.
- Mods : bouton « Voir en détail » (sélection ou URL) : fiche complète avec icône, description, captures, versions, licence, liens et compatibilité avec ton instance.
- Mods : recherche triée par popularité (Modrinth + CurseForge fusionnés), chargement infini en faisant défiler (des dizaines de milliers de résultats), les plus populaires s'affichent dès l'ouverture de la page.
- Mods : à chaque lancement (et via « Vérifier la compatibilité des mods »), contrôle selon la version de Minecraft : mise à jour si une version compatible existe, désactivation sinon (réactivation auto si redevenu compatible), dépendances manquantes installées. Évite les crashs.
## 1.3 beta

- Nouvel écran de chargement animé au démarrage (soleil, progression fluide, fondu vers le launcher).
- Navigation instantanée : changer de section ou d'onglet ne prend plus 2 secondes (cache des mods et de l'arrière-plan, pages préparées au démarrage).
- Animations : barre latérale et onglets avec indicateur qui glisse, fondu entre les pages, cartes d'actualités qui apparaissent une à une, intro du logo, bouton JOUER qui pulse, barre de progression fluide.
- Raccourcis clavier : Ctrl+1 à Ctrl+4 pour changer de section.
- Calcul d'empreinte CurseForge beaucoup plus rapide, avec cache entre deux lancements.

## 1.2.1 beta

- Correction : le temps de jeu n'était plus compté quand le launcher n'était pas en français.
- Les derniers messages encore en français (mise à jour auto, clé CurseForge refusée, astuce CurseForge) sont maintenant traduits.

## 1.2 beta

- Langue automatique : le launcher s'ouvre dans la langue de l'appareil (Français, English, Español, Deutsch, Português ; anglais par défaut sinon).
- Paramètres > Général > Langue : choix manuel de la langue (redémarrage du launcher requis).
- Dates des actualités affichées dans la langue choisie.

## 1.1.1 beta

- Une clé API CurseForge partagée est intégrée : la recherche CurseForge marche sans configuration.
- Conseil affiché dans la page Mods et dans les Paramètres : mets ta propre clé gratuite pour éviter la limite de requêtes ; message clair si la limite est atteinte.
- Texte de la page Mods corrigé (Modrinth + CurseForge).

## 1.1 beta

- Mods : recherche CurseForge en plus de Modrinth (clé API gratuite à coller dans Paramètres > Général), avec icônes des deux sources.
- Mods installés : les mods CurseForge sont reconnus par empreinte et affichent leur nom et leur icône.
- L'ID d'application Azure est maintenant intégré au launcher.
- Règle de numérotation des versions ajoutée (VERSIONING.md).

## 1.0 beta

- Première version beta, uniquement Minecraft: Java Edition.
- Interface inspirée du launcher officiel avec une identité solaire (thème ambre, logo).
- Actualités et notes de mise à jour Mojang mises à jour chaque jour ; toutes les images des actualités sont maintenant téléchargées (plus de cartes vides).
- Nouvelles versions de Minecraft détectées toutes les 5 minutes ; instances en « dernière version auto ».
- Dossier .minecraft partagé avec les autres launchers.
- Mods Modrinth avec icônes, auteur et téléchargements ; mods installés avec nom et icône, activer/désactiver, mise à jour en un clic.
- Skins : bibliothèque locale, import d'un .png et application directe à ton compte depuis le launcher (sans minecraft.net).
- Profils JVM, sauvegarde des mondes, serveur à rejoindre au lancement.
- Connexion Microsoft par code appareil, ID Azure réglable dans Paramètres > Comptes.

