# Journal des versions

## 0.8.0 — en préparation

### Gamebar et chat
- Gamebar branchée sur les vraies données Twitch : réabonnements, abonnements offerts et bits en plus des follows, abonnements et raids.
- Durée du live reprise de Twitch quand LENS ne diffuse pas lui-même (redémarrage en plein live, stream lancé ailleurs).

### Linux
- Input Display sous Linux : clavier, souris et manettes, lus dans `/dev/input` (groupe `input` requis).
- Capture Wayland : l'autorisation de partage d'écran est retenue tant que LENS tourne.
- « Son du PC » par PipeWire : LENS s'exclut de la capture, l'écoute A1 ne revient plus dans le stream. Repli automatique sur `parec`.
- Avertissement « Risque d'écho » quand l'écoute A1 et « Son du PC » partagent la sortie par défaut.

### Son de BLAST
- Le son antenne de BLAST Broadcaster arrive par le canal audio Aura : sur ce PC, ou depuis un autre PC du réseau local avec le mot de passe Aura. Pas de pilote ni de câble virtuel, sans la pré-écoute, et la tranche affiche le titre en cours.

## 0.7.0 — 21 décembre 2026

Première version publiée de Black-Lab LENS. C'est une préversion de test : elle couvre les jalons v0.1 à v0.7, la v1.0 sera la version stabilisée.

### Studio et rendu
- Scènes, sources, groupes, filtres de scène et de source, mode studio avec transitions.
- Rendu 100 % carte graphique (wgpu), image convertie en NV12 sur la carte, lecture en différé : le processeur n'attend plus la carte à chaque image.
- Projecteurs et multiview, capture d'écran d'une scène.
- Surface de dessin sur le programme : stylo, surligneur, ligne, flèche, rectangle, texte, gomme. Le dessin part dans le stream et l'enregistrement.
- Fond d'écran et glassmorphisme réglables, désactivables.

### Sources
- Écran, fenêtre, caméra, image, vidéo, couleur, texte, scène imbriquée.
- Chat à l'écran et Gamebar au niveau des outils du site : bulles ou liste, horizontal ou vertical, glow qui suit le son, reflet couleur ou RGB, simulation.
- Input Display (clavier, souris, manettes) sous Windows.

### Audio
- Mélangeur avec bus A1/A2 (écoute) et B1/B2 (stream, enregistrement). Le micro n'est jamais renvoyé dans le casque.
- Entrées réelles et virtuelles : son du PC, son d'une application, BLAST Broadcaster en un clic.
- Vumètres, LUFS, et Moniteur visuel avec spectre, goniomètre et corrélation de phase.

### Diffusion et enregistrement
- Stream vers Twitch, YouTube et Kick, multi-diffusion.
- Enregistrement en 3 pistes, avec pause.
- Replay (relecture des dernières secondes).
- Status Bar : CPU, GPU, mémoire vidéo, rendu, encodeur, pertes, réseau, avec historique et journal CSV.

### Pilotage
- Raccourcis globaux (Windows et X11).
- Aura : serveur compatible obs-websocket 5, pour BLAST et les outils prévus pour OBS.

### Installation
- Installateur Windows, AppImage et paquet .deb.
- Mise à jour automatique signée. Elle est refusée pendant un live et ne touche jamais la configuration.

### Limites connues
- FFmpeg n'est pas inclus sous Windows : `winget install Gyan.FFmpeg`, ou son chemin dans Paramètres › Diffusion.
- Linux : Input Display et raccourcis globaux sous Wayland pas encore disponibles.
- Connexions Twitch, YouTube et Kick encore à tester avec de vrais comptes.
