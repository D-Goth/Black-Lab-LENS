# Black-Lab LENS

**L.E.N.S. — Live Encoding & Network Studio**

Logiciel de production et de diffusion en direct, alternative à OBS, écrit entièrement en Rust (interface Tauri). Objectif : la puissance d'OBS sans sa consommation CPU/GPU/RAM, des modules intégrés toujours à jour, et une liaison native avec [BLAST Broadcaster](https://github.com/D-Goth/BLAST-Broadcaster) via **Aura**.

> Statut : conception. L'interface est validée en maquette, le squelette du code est posé.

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
| `lens-render` | Composition et rendu GPU, encodage matériel |
| `lens-audio` | Mélangeur multi-bus, vumètres, LUFS |
| `lens-output` | Diffusion RTMP/SRT, multi-diffusion, enregistrement |
| `lens-platforms` | Comptes Twitch, YouTube, Kick ; chat, statistiques, événements |
| `lens-input` | Clavier, souris, manettes |
| `lens-modules` | Contrat des modules, catalogue, chargement à chaud |
| `lens-aura` | Liaison avec BLAST Broadcaster |
| `lens-app` | Application (Tauri) |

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

## Documentation

- Feuille de route et jalons : [`docs/ROADMAP.md`](docs/ROADMAP.md)
- Connecter Twitch : [`docs/TWITCH.md`](docs/TWITCH.md)
- Diffuser (version de test) : [`docs/DIFFUSION.md`](docs/DIFFUSION.md)
- Codes de référence du code source : [`docs/REFERENCES.md`](docs/REFERENCES.md)

## Licence

CC BY-NC 4.0 — voir [LICENSE.md](LICENSE.md). Auteur : D-Goth / Black-Lab.fr
