# CLAUDE.md — Black-Lab LENS

Procédure de travail de Loïc (D-Goth), plus les conventions propres à ce dépôt.

## Communication
- Français, tutoiement, ton direct. Le résultat d'abord, pas de récapitulatif des étapes.
- Loïc est le lead : il peut interrompre pour ajouter ou modifier une demande. L'intégrer sans repartir de zéro.
- Loïc apprend Rust sur ce projet : les explications vont dans la réponse ou dans `docs/`, jamais dans le code.

## Règles Rust
- Edition 2024. `cargo fmt` et `cargo clippy --workspace --all-targets -- -D warnings` propres avant chaque commit.
- Pas de `unwrap()` ni `expect()` hors tests (imposé par les lints du workspace).
- `unsafe` interdit (`unsafe_code = "forbid"`).
- Erreurs : `thiserror` dans les bibliothèques, `anyhow` dans `lens-app`.
- Tests unitaires pour toute logique métier ; `cargo test --workspace` vert avant de pousser.
- Signaler chaque nouvelle crate ajoutée en dépendance.

## Nomenclature
- **Aucun commentaire explicatif dans le code.** Seulement un code `[XXX-NN]` au-dessus du bloc concerné.
- Numéros à la suite, jamais réutilisés. Chaque code est documenté dans `docs/REFERENCES.md` (code, définition, extrait).

| Préfixe | Crate |
|---|---|
| `COR` | lens-core |
| `RND` | lens-render |
| `AUD` | lens-audio |
| `OUT` | lens-output |
| `PLT` | lens-platforms |
| `INP` | lens-input |
| `MDL` | lens-modules |
| `AUR` | lens-aura |
| `APP` | lens-app |

## Règles d'architecture
1. Un module déchargé ne charge rien et ne lance aucune tâche.
2. Les modules ne parlent jamais directement aux plateformes : tout passe par `lens-platforms`, qui seul manipule les jetons.
3. Un module n'obtient que les capacités déclarées dans son manifeste et autorisées par l'utilisateur.
4. Tout texte externe passe par `lens_core::ExternalText` et s'affiche en texte brut (jamais interprété comme HTML).
5. Une mise à jour (de LENS ou d'un module) n'écrase jamais la configuration de l'utilisateur.
6. Secrets : trousseau du système (Secret Service / Gestionnaire d'identification Windows), jamais en clair, jamais dans les journaux (`Secret` masque son `Debug`).

## Interdits
- Aucun filigrane, signature cachée ou code « marqueur ».
- Aucun lien vers une conversation Claude (ligne `Claude-Session: …` ou autre) dans les commits, PR, issues ou fichiers.
- Aucune publicité, aucun traqueur, aucune télémétrie.
- Aucun secret dans le dépôt : fichiers `*.local.*` ignorés, fichiers `.example` versionnés.
- Pas de PowerShell : opérations de base de données livrées en requêtes SQL.

## Git
- Commits en français, courts, à l'impératif : `ajoute …`, `corrige …`, `refactorise …`.
- Une branche par fonctionnalité, fusion dans `main` quand c'est stable.
- Commits signés avec Claude comme auteur autorisés.
- CI : fmt, clippy, tests, build Linux et Windows.

## Interface
- Style sobre (référence elementary OS / macOS). Glassmorphisme disponible mais toujours désactivable.
- Personnalisation (couleurs, fond, thèmes) sauvegardée dans la configuration utilisateur.

## Licence
CC BY-NC 4.0. Pas de publication (crates.io, stores, annonces) sans l'accord de Loïc.
