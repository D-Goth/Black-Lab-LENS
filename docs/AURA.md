# Aura : piloter LENS depuis BLAST (ou un autre outil)

LENS embarque un serveur **compatible obs-websocket 5**, le protocole que BLAST Broadcaster utilise déjà pour parler à OBS. Tout outil qui sait piloter OBS 28+ (BLAST, Streamer.bot, Touch Portal, Stream Deck avec le plugin OBS, scripts maison) peut donc piloter LENS sans changement.

## Mise en route
1. Catalogue : le module **Aura Link** doit être chargé (il l'est par défaut).
2. Paramètres › **Aura** : coche **Activé**. Port par défaut : `4455`, comme OBS.
3. Mot de passe : **Générer**, puis **Enregistrer**. Il est rangé dans le trousseau du système.
4. Dans BLAST, connexion OBS : hôte `127.0.0.1`, port `4455`, même mot de passe.

La pastille en haut de LENS passe en vert avec le nombre de clients connectés.

Si OBS tourne en même temps sur le même PC avec son serveur WebSocket, change le port de l'un des deux.

## Sécurité
- Par défaut, Aura n'écoute que sur ce PC (`127.0.0.1`).
- **Ouvert au réseau local** écoute sur toutes les interfaces et **exige** un mot de passe.
- Authentification obs-websocket (défi et sel aléatoires à chaque connexion, comparaison en temps constant) ; un mauvais mot de passe est refusé après 1 s.
- 8 clients au plus, messages de 1 Mo au plus.
- Les captures demandées par un client ne peuvent écrire qu'une image neuve (`.png`/`.jpg`) dans un dossier existant : jamais d'écrasement.

## Ce que LENS comprend
| Domaine | Requêtes |
|---|---|
| Général | `GetVersion`, `GetStats` |
| Scènes | `GetSceneList`, `GetCurrentProgramScene`, `SetCurrentProgramScene`, `GetCurrentPreviewScene`, `SetCurrentPreviewScene`, `GetStudioModeEnabled`, `SetStudioModeEnabled`, `TriggerStudioModeTransition` |
| Stream | `GetStreamStatus`, `StartStream`, `StopStream`, `ToggleStream` |
| Enregistrement | `GetRecordStatus`, `StartRecord`, `StopRecord`, `ToggleRecord`, `PauseRecord`, `ResumeRecord`, `ToggleRecordPause` |
| Entrées | `GetInputList`, `GetInputMute`, `SetInputMute`, `ToggleInputMute`, `GetInputVolume`, `SetInputVolume`, `GetInputSettings`, `SetInputSettings` (sources Texte : `text`, `size`, `color`) |
| Captures | `SaveSourceScreenshot`, `GetSourceScreenshot` (pour une **scène**) |
| Replay | `GetReplayBufferStatus`, `StartReplayBuffer`, `StopReplayBuffer`, `ToggleReplayBuffer`, `SaveReplayBuffer`, `GetLastReplayBufferReplay` |

Les lots de requêtes (op 8) sont acceptés.

Événements envoyés : `CurrentProgramSceneChanged`, `CurrentPreviewSceneChanged`, `SceneListChanged`, `SceneCreated`, `SceneRemoved`, `SceneNameChanged`, `StudioModeStateChanged`, `StreamStateChanged`, `RecordStateChanged`, `InputMuteStateChanged`, `InputVolumeChanged`, `InputCreated`, `InputRemoved`, `InputNameChanged`, `ReplayBufferStateChanged`, `ReplayBufferSaved`.

Pas encore disponible (réponse d'erreur explicite) : pause d'enregistrement.

## Correspondances avec OBS
- **Entrées audio** = pistes du mélangeur. `inputUuid` = identifiant de la piste. Type : `wasapi_input_capture` / `wasapi_output_capture` sous Windows, `pulse_input_capture` / `pulse_output_capture` sous Linux, pour que les outils qui filtrent les entrées audio d'OBS (comme BLAST) les reconnaissent.
- **Autres entrées** = sources des scènes, de type `lens_<type>` (`lens_text`, `lens_screen`…), `inputUuid` = `source-<numéro>`.
- **Volume** : le curseur de LENS va de −60 à +12 dB ; `inputVolumeMul` est le gain linéaire correspondant.
- `sceneUuid` = numéro de la scène dans LENS.

## Pour BLAST
Rien d'obligatoire : la connexion OBS de BLAST fonctionne telle quelle. Améliorations possibles côté BLAST :
- Reconnaître LENS : `GetVersion` renvoie `"obsVersion": "LENS"` et `"platformDescription": "Black-Lab LENS x.y.z"`, pour afficher « LENS » au lieu de « OBS ».
- Le texte « Now Playing » vise une source **Texte** de LENS par son nom (`SetInputSettings` avec `inputSettings.text`).
- Les erreurs (`requestStatus.comment`) sont en français.
