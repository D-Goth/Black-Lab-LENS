# Black-Lab LENS

**L.E.N.S. — Live Encoding & Network Studio**

Logiciel de production et de diffusion en direct, alternative à OBS, écrit entièrement en Rust (interface Tauri). Objectif : la puissance d'OBS sans sa consommation CPU/GPU/RAM, des modules intégrés toujours à jour, et une liaison native avec [BLAST Broadcaster](https://github.com/D-Goth/BLAST-Broadcaster) via **Aura**.

> Statut : version de test, utilisée en live sur Twitch. On finit et on teste d'abord sous **Windows**, puis une passe dédiée à Linux (voir la feuille de route).

![Studio : aperçu et programme en mode studio, sources, mélangeur et Status Bar](docs/images/studio.png)

## Ce que LENS sait faire

- **Scènes et sources** : capture d'écran (Desktop Duplication sous Windows, portail Wayland sous Linux), fenêtre, webcam, vidéo, image, couleur, texte, scène imbriquée, groupes, recadrage, filtres (correction des couleurs, incrustation, netteté, défilement, glitch, bandes…), édition directe dans le Programme avec repères d'alignement.
- **Production** : mode studio (aperçu + programme), transitions (coupe, fondu, noir, glissement), projecteurs en fenêtre ou plein écran, multiview, captures d'écran d'une scène.
- **Moteur 100 % GPU** (wgpu) : composition, filtres et conversion NV12 pour l'encodeur faits par la carte graphique ; captures à la taille où elles sont affichées.
- **Audio** : mélangeur multi-bus (A1/A2 écoute, B1 stream, B2 enregistrement), son du PC et d'une application, vumètres et LUFS, piste micro séparée.
- **Diffusion et enregistrement** : FFmpeg (NVENC, AMF, QSV, VA-API ou x264), multi-diffusion Twitch / YouTube / Kick, enregistrement MKV multipiste, journal de diffusion seconde par seconde.
- **Plateformes** : comptes connectés une fois, chat unifié, statistiques, événements.
- **Overlays intégrés** : Gamebar, chat à l'écran, Input Display (clavier, souris, manettes Xbox / PlayStation / Switch), surface de dessin.
- **Aura** : serveur compatible obs-websocket 5 — BLAST Broadcaster, Streamer.bot, Touch Portal ou un Stream Deck pilotent LENS comme ils pilotent OBS.
- **Status Bar** : CPU, GPU, mémoire vidéo, RAM, temps de rendu, pertes d'images, débit et congestion, avec historique sur 30 ou 60 secondes.
- **Apparence** : verre dépoli désactivable, fonds fournis ou image personnelle, réglages du flou, de l'opacité et de l'assombrissement.

| Catalogue des modules | Paramètres |
|---|---|
| ![Catalogue : chaque module se charge ou se décharge d'un clic](docs/images/catalogue.png) | ![Paramètres : apparence et serveur Aura](docs/images/parametres.png) |

## Principes

- **Modules intégrés** : chaque module se charge ou se décharge d'un clic. Un module déchargé ne consomme rien.
- **Mises à jour sûres** : un module mis à jour garde ses réglages ; si la nouvelle version échoue, l'ancienne est restaurée.
- **Comptes centralisés** : Twitch, YouTube, Kick connectés une seule fois, jetons dans le trousseau du système. Les modules n'accèdent qu'aux capacités qu'ils déclarent.
- **Texte externe neutralisé** : tout texte venant des plateformes (pseudos, messages, titres) est nettoyé et affiché comme du texte brut.
- **Configuration préservée** : une mise à jour de LENS n'écrase jamais la configuration de l'utilisateur.

## Organisation

| Crate | Rôle |
|---|---|
| `lens-core` | Configuration utilisateur, texte externe, types communs |
| `lens-render` | Compositeur GPU (wgpu), filtres, texte, Gamebar, chat et Input Display dessinés |
| `lens-audio` | Mélangeur multi-bus, vumètres, LUFS, son du PC et des applications |
| `lens-output` | FFmpeg, publication RTMP en Rust, multi-diffusion, enregistrement multipiste, captures |
| `lens-platforms` | Comptes Twitch, YouTube, Kick ; chat, statistiques, événements |
| `lens-input` | Lecture de l'état clavier, souris, manettes (Input Display) |
| `lens-modules` | Contrat des modules, catalogue, chargement à chaud |
| `lens-aura` | Serveur Aura compatible obs-websocket 5 (BLAST, Streamer.bot…), voir `docs/AURA.md` |
| `lens-app` | Application (Tauri) |

## Installer

Quand une version est publiée : télécharger l'installateur Windows, l'AppImage ou le paquet .deb dans **Releases**. LENS se met ensuite à jour tout seul (Paramètres › À propos et mises à jour). Publier une version : [`docs/PUBLICATION.md`](docs/PUBLICATION.md).

## Compiler et lancer

Prérequis Linux (Kubuntu / Ubuntu 24.04) :

```bash
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libssl-dev libasound2-dev build-essential pkg-config
```

Prérequis Windows : Rust (via rustup) et les « Outils de génération C++ » de Visual Studio. WebView2 est déjà présent sur Windows 10/11.

```bash
cargo run -p lens-app
cargo test --workspace
```

Pour juger des performances (processeur, carte graphique), lance plutôt la version optimisée : `cargo run --release -p lens-app`. La version de développement est déjà en partie optimisée (`opt-level` 1 pour LENS, 2 pour les bibliothèques, informations de débogage réduites pour limiter la place prise par `target/`), mais la version optimisée reste la référence.

Pour diffuser ou enregistrer, LENS a besoin de **FFmpeg** (`sudo apt install ffmpeg` sous Kubuntu, voir `docs/DIFFUSION.md` pour Windows).

La configuration est enregistrée dans `~/.config/fr.black-lab.lens/config.json` (Linux) ou `%APPDATA%\fr.black-lab.lens\config.json` (Windows).

Cibles : Linux (Kubuntu) et Windows.

## Nomenclature du code

Le code ne contient pas de commentaires explicatifs : chaque bloc important porte un code `[XXX-NN]` (par exemple `[INP-04]`), et `docs/REFERENCES.md` donne pour chaque code sa définition et un extrait. Préfixes : `COR` lens-core, `RND` lens-render, `AUD` lens-audio, `OUT` lens-output, `PLT` lens-platforms, `INP` lens-input, `MDL` lens-modules, `AUR` lens-aura, `APP` lens-app. Les numéros se suivent et ne sont jamais réutilisés.

## Documentation

- Feuille de route et jalons : [`docs/ROADMAP.md`](docs/ROADMAP.md)
- Connecter Twitch : [`docs/TWITCH.md`](docs/TWITCH.md)
- Diffuser (version de test) : [`docs/DIFFUSION.md`](docs/DIFFUSION.md)
- Piloter LENS depuis BLAST ou un autre outil : [`docs/AURA.md`](docs/AURA.md)
- Filtres : [`docs/FILTRES.md`](docs/FILTRES.md)
- Codes de référence du code source : [`docs/REFERENCES.md`](docs/REFERENCES.md)

## Licence

CC BY-NC 4.0 — voir [LICENSE.md](LICENSE.md). Auteur : D-Goth / Black-Lab.fr
