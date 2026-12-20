# Publier une version de LENS

Une version publiée donne :

- un **installateur Windows** (`Black-Lab LENS_x.y.z_x64-setup.exe`), qui crée les raccourcis du menu Démarrer et du bureau ;
- une **AppImage** et un **paquet .deb** pour Linux ;
- un fichier `latest.json` signé, que LENS lit pour se mettre à jour tout seul.

Rien n'est publié sans toi : la publication ne part que quand **tu** pousses un tag `v…`.

## Une seule fois : la clé de signature

LENS refuse d'installer une mise à jour qui n'est pas signée par ta clé. On réutilise la clé de BLAST, dont la clé publique est déjà dans `crates/lens-app/tauri.conf.json`.

Dans le dépôt Black-Lab-LENS sur GitHub : **Settings › Secrets and variables › Actions › New repository secret**, puis recopie les deux secrets de BLAST :

- `TAURI_SIGNING_PRIVATE_KEY`
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`

Si tu préfères une clé propre à LENS, génère-la avec `npx @tauri-apps/cli signer generate -w ~/.tauri/lens.key`. Mets ensuite la clé publique affichée dans `plugins.updater.pubkey` de `tauri.conf.json`, et la clé privée et son mot de passe dans les deux secrets.

## Le dépôt doit être public pour les mises à jour

LENS interroge GitHub **sans identifiant** : sur un dépôt privé, il ne voit aucune version (« Aucune version publiée pour l'instant »). Tant que le dépôt reste privé, tu peux tout de même publier et télécharger les installateurs à la main. La mise à jour automatique fonctionnera dès que le dépôt sera public.

## Publier

1. Ajoute une section `## 0.8.0 — date` en tête de `CHANGELOG.md` : elle devient le texte de la version publiée.
2. Monte la version dans `Cargo.toml` (`[workspace.package] version = "0.8.0"`) et fusionne dans `main`.
3. Crée le tag et pousse-le :
   ```sh
   git tag v0.8.0
   git push origin v0.8.0
   ```
4. L'action **Publication** vérifie que le tag correspond à la version, construit Windows puis Linux, signe, et publie la version avec ses notes.

## FFmpeg

LENS utilise FFmpeg sans l'embarquer. Le paquet .deb l'installe comme dépendance. Sous Windows, installe-le une fois (`winget install Gyan.FFmpeg`) ou indique son chemin dans Paramètres › Diffusion.

## Côté utilisateur

- Paramètres › **À propos et mises à jour** : version installée, vérification au démarrage (activée par défaut), « Vérifier maintenant ».
- Quand une version plus récente existe, un bandeau le signale. **Installer et redémarrer** télécharge, vérifie la signature, installe et relance LENS.
- La mise à jour est refusée pendant un stream, un enregistrement ou un replay.
- La configuration n'est jamais touchée par une mise à jour.
- Une copie compilée depuis les sources signale la nouvelle version mais ne s'installe pas toute seule : `git pull` puis `cargo build`.
