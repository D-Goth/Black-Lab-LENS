# Feuille de route

Chaque version correspond à un **jalon GitHub** (onglet *Issues › Milestones*). Une fonctionnalité n'entre dans un jalon que si elle sert son objectif : le reste attend le jalon suivant.

**Ordre de travail** : on termine et on teste d'abord sous **Windows** (le système de diffusion principal). Linux continue de compiler et de passer les tests à chaque PR ; les parties propres à Linux sont listées dans « Passe Linux » ci-dessous et seront reprises ensuite sur la VM KDE.

| Version | Objectif | État |
|---|---|---|
| **v0.1 — Fondations** | Squelette, contrat des modules, configuration, application Tauri qui tient toujours dans la fenêtre | Terminé |
| **v0.2 — Comptes et plateformes** | Connexion Twitch, YouTube, Kick ; chat, stats et événements réels ; Gamebar branchée | En cours |
| **v0.3 — Audio** | Mélangeur multi-bus, entrées réelles et virtuelles, vumètres, LUFS | En cours |
| **v0.4 — Rendu et scènes** | Composition GPU, sources, aperçu/programme, mode studio, transitions | En cours |
| **v0.5 — Diffusion et enregistrement** | Encodage matériel, RTMP/SRT, multi-diffusion, enregistrement, vraies métriques de la Status Bar | En cours (version de test) |
| **v0.6 — Entrées et dessin** | Clavier/souris/manettes, Input Display, Surface de dessin, raccourcis globaux | En cours |
| **v0.7 — Aura** | Liaison avec BLAST Broadcaster | En cours |
| **v1.0 — Stabilisation** | Refactorisation, performances, modules restants, vérification de mise à jour, dévoilement | À venir |

## v0.1 — Fondations

- [x] Workspace Cargo (9 crates), lints stricts, CI Linux/Windows
- [x] Contrat des modules : charger / décharger, capacités, mise à jour avec retour arrière
- [x] Configuration utilisateur jamais écrasée, écriture atomique
- [x] Texte externe nettoyé (`ExternalText`), secrets masqués (`Secret`)
- [x] Application Tauri : Studio, Catalogue (25 modules, 26 depuis Infos de diffusion), Paramètres
- [x] Case Charger/Décharger et Glassmorphisme mémorisés
- [x] Fond d'écran sous le verre : 4 fonds fournis ou image personnelle, réglages du flou, de l'opacité des panneaux et de l'assombrissement
- [x] Mise en page responsive (testée de 1100×700 à 1920×1080)
- [x] Interface qui tient dans la fenêtre, fenêtre ouverte maximisée (#3)
- [x] Testé sur Kubuntu (VM 1920×1080)
- [x] Testé sur Windows 11

## v0.2 — Comptes et plateformes

- [x] Trousseau du système (Secret Service / Gestionnaire d'identification Windows)
- [x] Twitch : connexion sans secret (Device Code Flow), rafraîchissement, révocation
- [x] Twitch : viewers, followers, en direct (Helix, toutes les 30 s)
- [x] Twitch : chat, follows, abonnements, raids, début/fin de stream (EventSub WebSocket)
- [x] Écran Comptes, chat unifié et statistiques en direct dans le Studio
- [x] Connexion active seulement si Chat, Statistiques ou Gamebar est chargé
- [ ] Testé avec un vrai compte Twitch (Kubuntu et Windows)
- [x] Envoyer un message dans le chat depuis LENS (#12)
- [x] Modifier titre, catégorie et langue depuis LENS (#13)
- [ ] YouTube
- [ ] Kick
- [x] Gamebar et chat à l'écran au niveau du site (Stream Overlays, Overlay Builder) : modèles, couleurs, glow, reflet, simulation
- [x] Gamebar branchée sur les vraies données : viewers, followers, durée (de LENS ou de Twitch), follows, abonnements, réabonnements, abonnements offerts, bits, raids (à confirmer en live)

## v0.3 — Audio

- [x] Courbe de fader (−60 à +12 dB), gains, crête, RMS, LUFS (EBU R128)
- [x] Bus A1/A2 (écoute) et B1/B2 (stream, enregistrement), mixage d'un bloc testé
- [x] Règle du micro : jamais renvoyé dans le casque ou les enceintes (même avec une config modifiée à la main)
- [x] Capture réelle des entrées (cpal), vumètres et LUFS en direct dans le Studio
- [x] Fader, Muet, routage et entrées ajoutées mémorisés
- [x] Audio actif seulement si Mélangeur ou Moniteur visuel est chargé
- [ ] Testé avec un vrai micro (Kubuntu et Windows)
- [x] Moteur temps réel : mélange des entrées vers les bus, sortie A1 vers le casque, rééchantillonnage (#17)
- [x] Entrées virtuelles : son du PC, son d'une application, BLAST Broadcaster en un clic (#18)
- [x] Stream et enregistrement alimentés par le mélangeur ; enregistrement en 3 pistes (mix, micros seuls, sans micros)
- [x] Choix du rôle d'une entrée (Micro / Ligne) (#19)
- [x] Moniteur visuel : spectre, goniomètre et corrélation de phase, au choix du bus (#20)

## v0.5 — Diffusion et enregistrement (version de test)

- [x] Services Twitch (serveur auto), YouTube (RTMPS), Kick, Personnalisé
- [x] Clé de stream dans le trousseau, jamais dans une ligne de commande ni dans config.json
- [x] FFmpeg pour l'encodage (NVENC, Quick Sync, AMF, VA-API, x264 détectés en vrai)
- [x] Publication RTMP / RTMPS faite par LENS en Rust (FLV → rml_rtmp)
- [x] Mire de test ou écran entier, micro / bip / silence
- [x] Enregistrement MKV
- [x] Status Bar : ENC, DROP, NET, CONG réels
- [x] Testé de bout en bout vers un serveur RTMP local (diffusion et enregistrement)
- [ ] Testé vers Twitch / YouTube / Kick pour de vrai (Kubuntu et Windows)
- [x] Capture d'écran sous Wayland (portail PipeWire) — fenêtre de partage KDE vue, image à confirmer
- [x] Clé Twitch récupérée depuis le compte connecté, comme OBS
- [x] Reconnexion automatique (#24)
- [x] CPU / GPU (NVIDIA) / RAM dans la Status Bar (#25)
- [x] Multi-diffusion : un seul encodage, plusieurs services (#26)
- [x] Flux venant du rendu des scènes (v0.4)

## v0.6 — Entrées et dessin
- [x] Input Display sous Windows (voir v0.4)
- [x] Raccourcis globaux : scène, micro, stream, enregistrement, replay, transition, mode studio, aperçu, capture (Windows et X11 ; pas sous Wayland)
- [x] Surface de dessin : stylo, surligneur, ligne, flèche, rectangle, texte, gomme, annuler, tout effacer ; visible dans le stream, l'enregistrement et le replay
- [x] Input Display sous Linux (code fait, à tester sur Kubuntu)

## v0.7 — Aura
- [x] Serveur compatible obs-websocket 5 : BLAST (et Streamer.bot, Touch Portal, Stream Deck…) pilote scènes, stream, enregistrement, volumes, texte « Now Playing », captures
- [x] Mot de passe dans le trousseau, local par défaut, réseau local seulement avec mot de passe
- [ ] Côté BLAST : reconnaître LENS (`obsVersion` = `LENS`)
- [x] Son de BLAST vers LENS : capture de l'application BLAST (« BLAST Broadcaster (antenne) » dans le mélangeur)
- [x] Replay buffer (15 s à 5 min, sauvegarde sans réencodage, pilotable par Aura)
- [x] Pause d'enregistrement (bouton, raccourci, Aura ; le stream continue)

## Installation et mises à jour
- [x] Installateur Windows (raccourcis menu Démarrer et bureau), AppImage et .deb, construits et signés par GitHub Actions au push d'un tag (`docs/PUBLICATION.md`)
- [x] Vérification de nouvelle version au démarrage, bandeau, notes de version, installation signée en un clic (refusée en direct)
- [x] Ajouter les secrets de signature au dépôt, rendre les versions publiques, publier la première version (0.7.0)

## Performances (retours du premier live, 4 décembre)
- [x] Aperçu calculé par le moteur, en petit, et coupable pendant le live
- [x] Image du programme convertie en NV12 sur la carte graphique (plus de conversion FFmpeg sur le processeur)
- [x] Captures d'écran à la taille affichée, et seulement quand l'écran change (`dup_frames=0`)
- [x] Moins d'allocations par image, allocateur économe en mémoire vidéo
- [x] Status Bar avec historique en barres (30/60 s), GPU et mémoire vidéo toutes marques, temps de rendu et images répétées, mêmes mesures dans le journal CSV
- [ ] Mesurer sur le PC de diffusion (5800X + RX 6800 XT) avec la scène 2 écrans + caméra + chat
- [x] Lecture de l'image en différé (double tampon) : le processeur n'attend plus la carte à chaque image (temps de rendu divisé par trois dans la VM)
- [ ] Capture d'écran sans repasser par le processeur (texture partagée D3D11) : bloqué, demande du code `unsafe`, interdit dans le projet

## Passe Linux (après Windows)

- [x] Input Display : clavier, souris et manettes par evdev (`/dev/input`, groupe `input` : `sudo usermod -aG input $USER`) — à tester sur Kubuntu
- [x] Capture Wayland : autorisation retenue le temps de la session
- [ ] Capture Wayland : confirmer l'image sur Kubuntu, nom de LENS dans la fenêtre de partage
- [x] Son du PC sous Linux : éviter que l'écoute A1 soit recaptée
- [ ] Tests complets sur Kubuntu (stream, enregistrement, entrées système)

## Règle anti-éparpillement

Une nouvelle idée en cours de route ? Elle va dans une *issue* rattachée au bon jalon, pas dans la branche en cours.

## v0.4 — Rendu et scènes

- [x] Aperçu direct du programme (image réellement envoyée)
- [x] Scènes : ajouter, dupliquer, renommer, supprimer, ordonner
- [x] Sources : 10 types, propriétés, transformation, fusion, mise à l'échelle, ordre, visibilité, verrou, copier/coller (référence ou copie)
- [x] Filtres de sources : couleurs, fond vert, rogner, netteté, défilement, opacité ; copier/coller les filtres
- [x] Compositeur GPU (lens-render) : couleur, image, écran, fenêtre (Windows), webcam, média ; transformations, fusions, filtres (couleurs, fond vert, rogner, opacité, défilement, bandes, glitch, look photo)
- [x] Sources texte, Gamebar, chat à l'écran
- [x] Input Display sous Windows : clavier AZERTY/QWERTY, souris, manette XInput, badge d'écoute
- [x] Input Display : formats A-RPG, MOBA, MMO, clavier entier, souris seule, manette Xbox / PlayStation / Switch (modèles de l'outil black-lab.fr) ; couleurs Fond / Texte / Appui ; jusqu'à 6 couleurs de touches
- [x] Édition à la souris dans le Programme, scènes imbriquées, aperçu net et fluide
- [x] Vidéos en YUV converties sur la carte graphique
- [x] Netteté, ordre des filtres de couleur choisi par l'utilisateur
- [x] Filtres de scène
- [ ] Reprendre le filtre « Découpe en bandes » pour qu'il rende comme l'effet de référence (Fractured Frame)
- [x] Projecteurs (programme, aperçu studio) en fenêtre ou plein écran, multiview
- [x] Groupes de sources (sélection multiple, repli, masquage et verrou du groupe, déplacement et redimensionnement en bloc)
- [x] Capture d'écran d'une scène ou du programme (PNG dans le dossier d'enregistrement)
- [x] Mode studio (aperçu / programme) et transitions : coupe, fondu, fondu au noir, glissement
