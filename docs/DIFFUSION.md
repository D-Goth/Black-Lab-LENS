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

## 2 bis. Diffuser vers plusieurs services en même temps

En haut de **Paramètres › Diffusion**, coche les services dans **Diffuser vers** (par exemple Twitch + YouTube). Pour régler l'adresse ou la clé d'un service, choisis-le dans **Réglages d'un service** : chaque service garde sa propre adresse et sa propre clé.

LENS **n'encode qu'une seule fois** et envoie le même flux à chaque destination : la charge du PC ne double pas, seul le débit montant s'additionne (2 × 6 000 kb/s pour deux services à 6 000). NET affiche le total, CONG la destination la plus en difficulté.

Si une destination coupe, les autres continuent. La pastille indique `Kick reconnexion…` et LENS réessaie tout seul après 5, 5, 10, 10 puis toutes les 30 secondes.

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

- **Écran entier sous Windows** : avec FFmpeg 6 ou plus (la version gyan.dev convient), LENS capture l'écran par la carte graphique (`ddagrab`), comme OBS. Avec un FFmpeg plus ancien, il revient à `gdigrab`, plus lent : 1080p60 peut alors être instable.
- **Écran entier sous Kubuntu** : sous X11, la capture passe par `x11grab` ; sous **Wayland** (le mode par défaut de Plasma 6), elle passe par le portail du bureau et PipeWire (voir plus bas).
- GPU de la Status Bar : seulement les cartes NVIDIA pour l'instant (« — » sinon).

## Journal de diffusion

Chaque stream écrit un fichier `diffusion_<date>.csv` (bouton **Journaux de diffusion** dans Paramètres › Diffusion). Il contient, seconde par seconde, ce que LENS envoie à chaque destination : débit, horodatages vidéo/audio, images/s et vitesse de FFmpeg. Aucun secret dedans : on peut l'envoyer tel quel pour diagnostiquer un « Unstable » de Twitch Inspector.

## Ce qui est envoyé : la scène active

Il n'y a plus de choix de source vidéo dans les Paramètres : LENS envoie toujours la **scène active** du Studio. Il assemble lui-même les sources de la scène affichée (couleur, image, capture d'écran, fenêtre sous Windows, webcam, vidéo) avec leurs positions, modes de fusion et filtres, sur la carte graphique, puis envoie le résultat à FFmpeg. Changer de scène ou de réglage se voit en direct, dans l'aperçu comme dans le stream.

Seules les sources visibles de la scène active (et des scènes qu'elle contient) sont capturées.

## Disposer les sources dans le Programme

Clique sur une source dans le Programme (ou dans la liste Sources) : un cadre rouge apparaît avec des guides qui donnent la distance aux bords de l'écran. Glisse pour déplacer, tire une poignée pour redimensionner (coins : proportions gardées, **Maj** pour les libérer). La source s'aimante aux bords et au centre ; **Alt** désactive l'aimantation. Flèches du clavier : 1 px, **Maj** + flèches : 10 px.

## Scène dans une scène

**Ajouter une source › Scène** insère une autre scène comme une couche : prépare par exemple une scène « Caméra » avec ses filtres, puis ajoute-la dans toutes tes scènes. La modifier une fois la modifie partout.

### Kubuntu sous Wayland

Plasma 6 démarre par défaut en Wayland, qui interdit la capture d'écran classique. LENS passe alors par le portail du bureau :

1. Installe GStreamer (une fois) :
   ```sh
   sudo apt install gstreamer1.0-tools gstreamer1.0-pipewire
   ```
2. Ajoute une source « Capture d'écran » (ou « Capture de fenêtre ») et rends-la visible dans la scène active, programme lancé (aperçu ou diffusion).
3. Plasma ouvre sa fenêtre « Partage d'écran » : choisis l'écran ou la fenêtre, puis **Partager**. La source affiche « En attente d'autorisation » jusque-là.

L'autorisation est redemandée à chaque ouverture de la source (rien n'est mémorisé). Si tu refuses, ou si GStreamer manque, la source affiche le message correspondant.

La source vidéo par défaut des nouvelles configurations est maintenant « Scène active (compositeur) ».

## Son : le mélangeur LENS

Avec la source audio **Mélangeur LENS** (Paramètres › Diffusion), le stream reçoit le bus **B1** et l'enregistrement le bus **B2**. Si les modules audio sont déchargés, LENS revient au micro par défaut, capté directement par FFmpeg.

### Entrées « Son du PC »

Dans le mélangeur, **Ajouter une entrée** propose :

- **Son du PC (tout)** : tout ce que l'ordinateur joue. Sous Windows, LENS s'exclut lui-même (ton écoute A1 ne revient pas dans le stream).
- **Une application…** : choisis dans la liste des applis qui jouent du son, ou indique son exécutable (**Parcourir…**) si elle n'est pas lancée : LENS l'attend.

Exemple : 1) Son du PC, que tu coupes quand tu utilises les autres ; 2) le jeu ; 3) Spotify, foobar2000 ou BLAST. Chaque tranche a son volume et son bouton Muet. Ces entrées ne vont jamais dans le casque via LENS (tu les entends déjà).

- **Windows** : Windows 10 version 2004 ou plus récent.
- **Linux (Kubuntu)** : il faut `parec` et `pactl` (`sudo apt install pulseaudio-utils`). Pour une appli, LENS crée une sortie virtuelle « LENS-<nom> » le temps de la capture ; elle disparaît à la fermeture de l'entrée. Ce que tu écoutes via A1 est aussi entendu par « Son du PC » sous Linux : pour l'écoute, préfère un casque sur une autre sortie.

### Enregistrement en pistes séparées

Le fichier MKV contient trois pistes audio : **Mix complet**, **Micros seuls**, **Sans les micros**. Si une alerte a couvert ta voix, remonte la piste « Micros seuls » au montage (Kdenlive, DaVinci Resolve, Shotcut… lisent les pistes séparément).
