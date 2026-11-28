# Diffuser avec LENS (version de test)

Cette première version de la diffusion sert à **valider la connexion à ton service** (Twitch, YouTube, Kick ou un serveur RTMP perso) : elle envoie une **mire de test** ou **ton écran entier**, avec ton **micro**, un **bip** ou rien. Les scènes et sources du Studio arriveront avec `lens-render` (v0.4).

## Comment ça marche

```
FFmpeg (encodage H.264 + AAC) ──FLV──▶ LENS (Rust) ──RTMP / RTMPS──▶ Twitch / YouTube / Kick
```

- **FFmpeg** encode la vidéo et le son (avec ta carte graphique si possible : NVENC, Quick Sync, AMF, VA-API).
- **LENS** se connecte lui-même au serveur et publie le flux. La **clé de stream reste dans LENS** : elle n'apparaît ni dans la liste des processus, ni dans le Gestionnaire des tâches, ni dans un fichier.
- Comme c'est LENS qui envoie les données, la Status Bar affiche le **vrai débit réseau (NET)** et la **congestion (CONG)**.

## 1. Installer FFmpeg

**Kubuntu**
```bash
sudo apt install ffmpeg
```

**Windows**
1. Télécharge une version « release full » sur https://www.gyan.dev/ffmpeg/builds/ (elle contient NVENC, Quick Sync et AMF).
2. Décompresse-la et copie `bin\ffmpeg.exe` **à côté de `lens.exe`** (`target\debug\` ou `target\release\`), ou ajoute le dossier `bin` à ton `PATH`, ou indique son chemin dans Paramètres › Diffusion.

Dans **Paramètres › Diffusion**, la ligne FFmpeg doit afficher « FFmpeg x.y trouvé · N encodeur(s) utilisable(s) ». Bouton **Détecter** pour relancer la recherche.

## 2. Choisir le service et la clé

| Service | Serveur | Où trouver la clé |
|---|---|---|
| **Twitch** | automatique (`rtmp://live.twitch.tv/app`) | **Rien à copier** si ton compte est connecté (Paramètres › Comptes) : LENS récupère la clé tout seul. Sinon : Tableau de bord des créateurs › Paramètres › Stream |
| **YouTube** | automatique (RTMPS, port 443) | YouTube Studio › Passer en direct › Diffuser › Clé de flux |
| **Kick** | à copier : « Stream URL » (`rtmps://…/app/`) | Tableau de bord Kick › Paramètres › Stream › Stream Key |
| **Personnalisé** | n'importe quel `rtmp://` ou `rtmps://` | celle de ton serveur |

Colle la clé, **Enregistrer la clé** : elle part dans le trousseau du système (KWallet sous Kubuntu, Gestionnaire d'identification sous Windows). Seuls les 4 derniers caractères s'affichent ensuite.

> Astuce Twitch : coche **Mode test Twitch** pour diffuser sans être visible en direct (le flux apparaît seulement dans Twitch Inspector).

## 3. Réglages conseillés

| Réglage | Conseil |
|---|---|
| Résolution / images/s | 1920×1080 à 60 i/s si ta connexion suit, sinon 1280×720 à 60 |
| Encodeur | Automatique (prend le GPU s'il est utilisable) |
| Débit vidéo | Twitch : 6 000 kb/s max ; YouTube : 6 000 à 9 000 |
| Débit audio | 160 kb/s |

LENS envoie une image clé toutes les 2 secondes, en débit constant (exigé par Twitch).

## 4. Lancer

**Commencer le stream** dans la barre du haut : la pastille passe à `LIVE 00:00:01`, la Status Bar affiche ENC, DROP, NET et CONG. **Enregistrer** crée un fichier `.mkv` dans ton dossier Vidéos (ou celui choisi).

## Limites de cette version

- **Écran entier sous Kubuntu** : la capture passe par X11. Sous **Wayland** (le mode par défaut de Plasma 6), l'image sera noire ou refusée : utilise la mire de test pour l'instant. La capture Wayland (portail PipeWire) est prévue.
- Pas encore de reconnexion automatique si le réseau coupe.
- CPU, GPU et RAM de la Status Bar restent à « — » pour l'instant.
