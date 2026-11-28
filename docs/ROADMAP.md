# Feuille de route

Chaque version correspond à un **jalon GitHub** (onglet *Issues › Milestones*). Une fonctionnalité n'entre dans un jalon que si elle sert son objectif : le reste attend le jalon suivant.

| Version | Objectif | État |
|---|---|---|
| **v0.1 — Fondations** | Squelette, contrat des modules, configuration, application Tauri qui tient toujours dans la fenêtre | Terminé |
| **v0.2 — Comptes et plateformes** | Connexion Twitch, YouTube, Kick ; chat, stats et événements réels ; Gamebar branchée | En cours |
| **v0.3 — Audio** | Mélangeur multi-bus, entrées réelles et virtuelles, vumètres, LUFS | En cours |
| **v0.4 — Rendu et scènes** | Composition GPU, sources, aperçu/programme, mode studio, transitions | À venir |
| **v0.5 — Diffusion et enregistrement** | Encodage matériel, RTMP/SRT, multi-diffusion, enregistrement, vraies métriques de la Status Bar | En cours (version de test) |
| **v0.6 — Entrées et dessin** | Clavier/souris/manettes, Input Display, Surface de dessin, raccourcis globaux | À venir |
| **v0.7 — Aura** | Liaison avec BLAST Broadcaster | À venir |
| **v1.0 — Stabilisation** | Refactorisation, performances, modules restants, vérification de mise à jour, dévoilement | À venir |

## v0.1 — Fondations

- [x] Workspace Cargo (9 crates), lints stricts, CI Linux/Windows
- [x] Contrat des modules : charger / décharger, capacités, mise à jour avec retour arrière
- [x] Configuration utilisateur jamais écrasée, écriture atomique
- [x] Texte externe nettoyé (`ExternalText`), secrets masqués (`Secret`)
- [x] Application Tauri : Studio, Catalogue (25 modules), Paramètres
- [x] Case Charger/Décharger et Glassmorphisme mémorisés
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
- [ ] Envoyer un message dans le chat depuis LENS
- [ ] Modifier titre et catégorie depuis LENS
- [ ] YouTube
- [ ] Kick
- [ ] Gamebar branchée sur les vraies données

## v0.3 — Audio

- [x] Courbe de fader (−60 à +12 dB), gains, crête, RMS, LUFS (EBU R128)
- [x] Bus A1/A2 (écoute) et B1/B2 (stream, enregistrement), mixage d'un bloc testé
- [x] Règle du micro : jamais renvoyé dans le casque ou les enceintes (même avec une config modifiée à la main)
- [x] Capture réelle des entrées (cpal), vumètres et LUFS en direct dans le Studio
- [x] Fader, Muet, routage et entrées ajoutées mémorisés
- [x] Audio actif seulement si Mélangeur ou Moniteur visuel est chargé
- [ ] Testé avec un vrai micro (Kubuntu et Windows)
- [ ] Moteur temps réel : mélange des entrées vers les bus, sortie A1 vers le casque
- [ ] Entrées virtuelles (son du bureau, d'une application, BLAST via Aura)
- [ ] Choix du rôle d'une entrée (Micro / Ligne)
- [ ] Moniteur visuel : spectre et goniomètre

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
- [ ] Capture d'écran sous Wayland (portail PipeWire)
- [ ] Reconnexion automatique
- [ ] CPU / GPU / RAM dans la Status Bar
- [ ] Multi-diffusion (plusieurs services en même temps)
- [ ] Flux venant du rendu des scènes (v0.4)

## Règle anti-éparpillement

Une nouvelle idée en cours de route ? Elle va dans une *issue* rattachée au bon jalon, pas dans la branche en cours.
