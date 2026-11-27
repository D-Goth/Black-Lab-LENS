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

## Compiler

```bash
cargo build --workspace
cargo test --workspace
cargo run -p lens-app
```

Cibles : Linux (Kubuntu) et Windows.

## Documentation

- Codes de référence du code source : [`docs/REFERENCES.md`](docs/REFERENCES.md)

## Licence

CC BY-NC 4.0 — voir [LICENSE.md](LICENSE.md). Auteur : D-Goth / Black-Lab.fr
