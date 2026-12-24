# Black-Lab LENS

**L.E.N.S. — Live Encoding & Network Studio**

Logiciel de production et de diffusion en direct, alternative à OBS, écrit entièrement en Rust (interface Tauri). Il vise la puissance d'OBS sans sa consommation CPU, GPU et mémoire, avec des modules intégrés toujours à jour et une liaison native avec [BLAST Broadcaster](https://github.com/D-Goth/BLAST-Broadcaster) via **Aura**.

> **Préversion de test (0.7).** LENS est déjà utilisé en direct sur Twitch, mais tout n'est pas encore stabilisé. Windows est la plateforme la plus testée ; une passe dédiée à Linux est prévue. Voir la [feuille de route](docs/ROADMAP.md) et le [journal des versions](CHANGELOG.md).

![Studio : aperçu et programme en mode studio, sources, mélangeur et Status Bar](docs/images/studio.png)

## Installer

1. Téléchargez la dernière version dans [**Releases**](https://github.com/D-Goth/Black-Lab-LENS/releases/latest) :
   - **Windows 10/11** : `Black-Lab.LENS_x.y.z_x64-setup.exe` ;
   - **Linux** : le paquet `.deb` (Ubuntu, Kubuntu, Debian) ou l'`AppImage` (autres distributions).
2. Installez **FFmpeg**, indispensable pour diffuser et enregistrer :
   - Windows : `winget install Gyan.FFmpeg`, ou indiquez le chemin de `ffmpeg.exe` dans Paramètres › Diffusion ;
   - Linux : installé automatiquement avec le `.deb`, sinon `sudo apt install ffmpeg`.
   - Linux, pour l'Input Display : `sudo usermod -aG input $USER`, puis fermez et rouvrez votre session (lecture des touches dans `/dev/input`).
3. Lancez LENS. Les mises à jour suivantes s'installent depuis l'application (Paramètres › À propos et mises à jour). Elles sont signées, jamais appliquées pendant un direct, et ne touchent pas à votre configuration.

## Ce que LENS sait faire

- **Scènes et sources** : capture d'écran (Desktop Duplication sous Windows, portail Wayland sous Linux), fenêtre, webcam, vidéo, image, couleur, texte, scène imbriquée, groupes, recadrage, filtres (correction des couleurs, incrustation, netteté, défilement, glitch, bandes…), édition directe dans le Programme avec repères d'alignement.
- **Production** : mode studio (aperçu et programme), transitions (coupe, fondu, noir, glissement), projecteurs en fenêtre ou plein écran, multiview, captures d'écran d'une scène, surface de dessin visible par les spectateurs.
- **Moteur 100 % GPU** (wgpu) : composition, filtres et conversion NV12 pour l'encodeur sont faits par la carte graphique, et le processeur n'attend pas la carte à chaque image.
- **Audio** : mélangeur multi-bus (A1/A2 écoute, B1 stream, B2 enregistrement), son du PC ou d'une application, son antenne de BLAST par le canal audio Aura (sur ce PC ou en réseau local, titre en cours affiché), vumètres et LUFS, spectre, goniomètre et corrélation de phase.
- **Diffusion et enregistrement** : FFmpeg (NVENC, AMF, QSV, VA-API ou x264), multi-diffusion Twitch / YouTube / Kick, enregistrement MKV en trois pistes avec pause, replay des dernières secondes, journal de diffusion seconde par seconde.
- **Plateformes** : comptes connectés une seule fois, chat unifié, statistiques, événements, titre et catégorie modifiables depuis le Studio.
- **Overlays intégrés** : Gamebar (horizontale ou verticale, glow qui suit le son), chat à l'écran (bulles ou liste, reflet RGB), Input Display (clavier, souris, manettes Xbox / PlayStation / Switch).
- **Raccourcis globaux** : scènes, micro, stream, enregistrement, replay, transition, capture, même quand LENS n'a pas le focus.
- **Aura** : serveur compatible obs-websocket 5. BLAST Broadcaster, Streamer.bot, Touch Portal ou un Stream Deck pilotent LENS comme ils pilotent OBS.
- **Status Bar** : CPU, GPU, mémoire vidéo, RAM, temps de rendu, pertes d'images, débit et congestion, avec historique sur 30 ou 60 secondes.
- **Apparence** : verre dépoli désactivable, fonds fournis ou image personnelle, réglages du flou, de l'opacité et de l'assombrissement.

| Catalogue des modules | Paramètres |
|---|---|
| ![Catalogue : chaque module se charge ou se décharge d'un clic](docs/images/catalogue.png) | ![Paramètres : apparence et serveur Aura](docs/images/parametres.png) |

## Principes

- **Modules intégrés** : chaque module se charge ou se décharge d'un clic. Un module déchargé ne consomme rien.
- **Comptes centralisés** : Twitch, YouTube et Kick sont connectés une seule fois, les jetons restent dans le trousseau du système. Un module n'obtient que les accès qu'il déclare.
- **Texte externe neutralisé** : tout texte venant des plateformes (pseudos, messages, titres) est nettoyé et affiché comme du texte brut.
- **Configuration préservée** : une mise à jour de LENS ou d'un module n'écrase jamais vos réglages.
- **Aucune publicité, aucun traqueur, aucune télémétrie.**

## Guides

- [Diffuser et enregistrer](docs/DIFFUSION.md)
- [Connecter Twitch](docs/TWITCH.md)
- [Piloter LENS depuis BLAST ou un autre outil (Aura)](docs/AURA.md)
- [Filtres](docs/FILTRES.md)
- [Feuille de route](docs/ROADMAP.md)

La configuration est enregistrée dans `~/.config/fr.black-lab.lens/config.json` (Linux) ou `%APPDATA%\fr.black-lab.lens\config.json` (Windows).

## Compiler depuis les sources

Prérequis Linux (Ubuntu / Kubuntu 24.04) :

```bash
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libssl-dev libasound2-dev build-essential pkg-config ffmpeg
```

Prérequis Windows : Rust (via [rustup](https://rustup.rs)) et les « Outils de génération C++ » de Visual Studio. WebView2 est déjà présent sous Windows 10/11.

```bash
cargo run -p lens-app            # lancer en version de développement
cargo run --release -p lens-app  # version optimisée, à utiliser pour juger des performances
cargo test --workspace           # tests
```

### Organisation du code

| Crate | Rôle |
|---|---|
| `lens-core` | Configuration utilisateur, scènes, texte externe, types communs |
| `lens-render` | Compositeur GPU (wgpu), filtres, texte, overlays dessinés |
| `lens-audio` | Mélangeur multi-bus, vumètres, LUFS, analyse, son du PC et des applications |
| `lens-output` | FFmpeg, publication RTMP en Rust, multi-diffusion, enregistrement, replay |
| `lens-platforms` | Comptes Twitch, YouTube, Kick ; chat, statistiques, événements |
| `lens-input` | État du clavier, de la souris et des manettes (Input Display) |
| `lens-modules` | Contrat des modules, catalogue, chargement à chaud |
| `lens-aura` | Serveur Aura compatible obs-websocket 5 |
| `lens-app` | Application (Tauri) |

### Nomenclature

Le code ne contient pas de commentaires explicatifs. Chaque bloc important porte un code `[XXX-NN]` (par exemple `[INP-04]`), et [`docs/REFERENCES.md`](docs/REFERENCES.md) donne pour chaque code sa définition et un extrait. Préfixes : `COR` lens-core, `RND` lens-render, `AUD` lens-audio, `OUT` lens-output, `PLT` lens-platforms, `INP` lens-input, `MDL` lens-modules, `AUR` lens-aura, `APP` lens-app. Les numéros se suivent et ne sont jamais réutilisés.

La publication d'une version est décrite dans [`docs/PUBLICATION.md`](docs/PUBLICATION.md).

## Signaler un problème

Ouvrez une [issue](https://github.com/D-Goth/Black-Lab-LENS/issues) en précisant votre système, votre carte graphique et la version de LENS. Pour un souci de diffusion, joignez le journal de diffusion (bouton **Journaux de diffusion** dans Paramètres › Diffusion) : il ne contient aucune clé ni aucun mot de passe.

## Licence

[CC BY-NC 4.0](LICENSE.md) : utilisation, modification et partage libres, sans usage commercial. Auteur : D-Goth / Black-Lab.fr
