# Filtres visuels prévus

Ces filtres seront calculés par le compositeur (lens-render, shaders WGSL sur la carte graphique). Les réglages sont déjà prévus ici pour qu'ils soient enregistrés dès que l'effet existe.

Plusieurs s'inspirent de filtres OBS en Lua publiés par **蓬莱軒 (Horaiken, x.com/HoraiChan)** et utilisés par Loïc. Le code de LENS sera **réécrit** : aucun shader n'est copié. Si un effet reprend une idée précise de l'auteur, il sera crédité dans « À propos ». Avant toute publication, vérifier les conditions d'utilisation de ses scripts.

## Déjà enregistrés (réglages disponibles, rendu à venir)

| Filtre | Réglages |
|---|---|
| Correction des couleurs | luminosité, contraste, saturation, gamma |
| Incrustation (fond vert) | teinte de la clé, similarité, lissage, débordement |
| Rogner | gauche, haut, droite, bas |
| Netteté | intensité |
| Défilement | vitesse horizontale, verticale |
| Opacité | opacité |
| Découpe en bandes | nombre, orientation, mouvement, vitesse, décalage, formes aléatoires, graine, **look des bandes** (un des 12 looks, appliqué à toutes les bandes, une sur deux, au hasard ou en dégradé), intensité du look, espace entre bandes, **bords** (sans bord : l'image reboucle ; butée : les bandes font l'aller-retour et laissent un vide au bord) |
| Look photo | 12 looks (vintage, noir et blanc, sépia, teal & orange, cyberpunk, duotone, VHS, pastel, glacé, néon, infrarouge), intensité, grain, vignettage, délavé, température |
| Glitch | intensité, fréquence, taille des blocs, décalage RVB, bruit, lignes de balayage, graine |

## À ajouter avec le compositeur

### Bloc fracturé (inspiré de « Fractured Frame »)
Masque la source en blocs séparés, horizontaux ou verticaux, avec un espace entre eux. Le cadre peut être incliné, et chaque bloc peut varier au hasard (largeur, hauteur, position) ou osciller dans le temps.
Réglages : orientation, nombre de blocs (2–40), espace (px), inclinaison (−45…45°), largeur et hauteur du cadre (%), aléatoire par bloc (largeur, position en largeur, hauteur, position en hauteur, graine), oscillation par bloc (les mêmes quatre axes et la vitesse).
Note : prévu pour enrichir « Découpe en bandes » plutôt que d'en faire un doublon.

### Fenêtre ronde sci-fi (inspiré de « Sci-Fi Corner Wipe »)
Découpe la source dans un cercle qui se déforme lentement, avec un anneau lumineux coloré. Pratique pour une webcam.
Réglages : taille, position horizontale et verticale (%), déformation, vitesse, teinte de l'anneau (−180…180°), épaisseur de l'anneau (px), couleur de fond.

### Écran holographique (inspiré de « Holographic Display »)
Transforme une capture en projection : légère perspective, dégradé violet-bleu, bord clair, parasites horizontaux.
Réglages : opacité, coloration, luminosité, inclinaison, miroir horizontal, parasites (oui / non).

### Panneau 3D (inspiré de « 3D Panel »)
Affiche la source sur une plaque épaisse aux coins arrondis, orientable en 3D, avec éclairage et une image au dos.
Réglages : taille, inclinaisons X / Y / Z, position, épaisseur, arrondi des coins, luminosité, côté de la lumière (gauche / droite), flottement, flottement de l'angle, image et taille de l'image du dos.

### Bloc 3D (inspiré de « 3D Block »)
Comme le panneau, mais l'épaisseur suit la forme réelle de la source (son canal de transparence) : un logo détouré devient un objet en relief.
Réglages : ceux du panneau, sans les coins arrondis.

### Horloge en verre (inspiré de « Glass Clock »)
Affiche l'heure et la date en chiffres de verre qui déforment l'image derrière, avec reflets et teinte de pierre précieuse.
Réglages : taille, position, teinte de l'heure (14 pierres), luminosité de l'heure, afficher la date, date au-dessus ou en dessous, teinte et luminosité de la date.
Note : c'est plutôt une source (horloge) qu'un filtre ; elle rejoindra la Gamebar.

### Verre dépoli
Flou de fond façon glassmorphisme pour une zone de la scène. Réglages à définir avec Loïc.

### ASMR PAD
À voir avec Loïc (contenu du dossier non transmis).
