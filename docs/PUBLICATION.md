# Publier une version de LENS

Une version publiée donne :

- un **installateur Windows** (`Black-Lab LENS_x.y.z_x64-setup.exe`), qui crée les raccourcis du menu Démarrer et du bureau ;
- une **AppImage** et un **paquet .deb** pour Linux ;
- un fichier `latest.json` signé, que LENS lit pour se mettre à jour tout seul.

Rien n'est publié automatiquement : la publication ne part que quand le mainteneur pousse un tag `v…`.

## Une seule fois : la clé de signature

LENS refuse d'installer une mise à jour qui n'est pas signée par sa clé. LENS a sa propre clé, distincte de celle de BLAST. Sa clé publique (`A7597476E5D127D4`) est dans `plugins.updater.pubkey` de `crates/lens-app/tauri.conf.json`.

La clé privée reste chez le mainteneur (`~/.tauri/lens.key`), avec son mot de passe. Dans le dépôt Black-Lab-LENS sur GitHub : **Settings › Secrets and variables › Actions › New repository secret** :

- `TAURI_SIGNING_PRIVATE_KEY` : le contenu de `lens.key` (la clé privée, pas `lens.key.pub`) ;
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` : son mot de passe.

GitHub ne laisse jamais relire un secret : `lens.key` et son mot de passe doivent être gardés en lieu sûr. Sans eux, impossible de signer une nouvelle version que les copies déjà installées accepteraient. Il faudrait alors une nouvelle clé, et chacun devrait réinstaller LENS à la main une fois.

## Publier

1. Ajoutez une section `## 0.8.0 — date` en tête de `CHANGELOG.md` : elle devient le texte de la version publiée.
2. Montez la version dans `Cargo.toml` (`[workspace.package] version = "0.8.0"`) et fusionnez dans `main`.
3. Lancez le script de publication depuis votre clone :
   - Linux : `scripts/publier.sh`
   - Windows : `scripts\publier.bat`

Le script lit la version de `main`, vérifie que `CHANGELOG.md` a sa section, demande confirmation puis pose le tag `v0.8.0`. Il donne ensuite le lien du suivi. L'action **Publication** construit Windows puis Linux, signe, et publie la version avec ses notes.

### Si la publication échoue

Ne supprimez pas le passage dans Actions : son journal dit ce qui coince. Corrigez la cause (un secret, par exemple), puis relancez simplement le script. Il voit que le tag existe déjà, propose de le reposer, et la publication repart. Le brouillon de version déjà créé est repris tel quel.

## FFmpeg

LENS utilise FFmpeg sans l'embarquer. Le paquet .deb l'installe comme dépendance. Sous Windows, installez-le une fois (`winget install Gyan.FFmpeg`) ou indiquez son chemin dans Paramètres › Diffusion.

## Côté utilisateur

- Paramètres › **À propos et mises à jour** : version installée, vérification au démarrage (activée par défaut), « Vérifier maintenant ».
- Quand une version plus récente existe, un bandeau le signale. **Installer et redémarrer** télécharge, vérifie la signature, installe et relance LENS.
- La mise à jour est refusée pendant un stream, un enregistrement ou un replay.
- La configuration n'est jamais touchée par une mise à jour.
- Une copie compilée depuis les sources signale la nouvelle version mais ne s'installe pas toute seule : `git pull` puis `cargo build`.
