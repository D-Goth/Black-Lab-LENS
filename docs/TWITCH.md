# Connecter Twitch à LENS

LENS se connecte à Twitch avec le **Device Code Flow** : pas de serveur à exposer, pas de Client Secret. Vous créez une seule fois une « application » Twitch, qui vous donne un **Client ID** (un identifiant public, pas un secret).

## 1. Créer l'application Twitch (une seule fois)

1. Allez sur https://dev.twitch.tv/console/apps et connectez-vous.
2. **Register Your Application** (Enregistrer votre application) :
   - **Name** : par exemple `Black-Lab LENS <votre pseudo>` (le nom doit être unique sur Twitch).
   - **OAuth Redirect URLs** : `http://localhost` (obligatoire dans le formulaire, LENS ne s'en sert pas).
   - **Category** : `Broadcaster Suite`.
   - **Client Type** : **Public**. C'est ce qui autorise la connexion sans secret.
3. Validez, puis ouvrez l'application : copiez le **Client ID**.

## 2. Dans LENS

1. **Paramètres › Comptes et plateformes › Twitch** : collez le Client ID, puis **Enregistrer**.
2. **Se connecter avec Twitch** : LENS affiche un code d'activation.
3. **Ouvrir twitch.tv/activate** : votre navigateur s'ouvre, vérifiez que le code affiché est le même, puis autorisez.
4. LENS se connecte tout seul. Le jeton est rangé dans le trousseau du système (KWallet / GNOME Keyring via Secret Service sous Linux, Gestionnaire d'identification sous Windows).

Le compte reste lié entre deux lancements. **Déconnecter** révoque le jeton chez Twitch et le supprime du trousseau.

## Autorisations demandées

| Scope | Pourquoi |
|---|---|
| `user:read:chat` | Lire votre chat (module Chat unifié) |
| `user:write:chat` | Répondre depuis le Studio (champ sous le chat) |
| `moderator:read:followers` | Nombre de followers et alertes de follow |
| `channel:read:subscriptions` | Alertes d'abonnement (ignoré si votre chaîne n'est pas affiliée) |
| `channel:manage:broadcast` | Modifier titre, catégorie et langue (panneau Infos de diffusion) |
| `channel:read:stream_key` | Récupérer votre clé de stream pour diffuser, comme le bouton « Connecter le compte » d'OBS |
| `bits:read` | Bits reçus (Gamebar et chat). Un compte connecté avant l'ajout de cette autorisation doit être reconnecté pour voir les bits ; le reste fonctionne sans |

## Clé de stream automatique

Une fois le compte connecté, **Paramètres › Diffusion** n'a plus besoin de la clé : au clic sur **Commencer le stream**, LENS la demande à Twitch (`GET /helix/streams/key`), la garde en mémoire le temps de la diffusion, et ne l'affiche ni ne l'enregistre. Si vous réinitialisez votre clé sur Twitch, LENS récupère la nouvelle tout seul.

Si votre compte a été connecté avec une version antérieure à l'arrivée de cette fonction, **reconnectez-le** (Déconnecter puis Se connecter) pour accorder l'autorisation `channel:read:stream_key`.

Case **Mode test Twitch** : ajoute `?bandwidthtest=true` à la clé, le flux n'est visible que dans https://inspector.twitch.tv.

## Quand LENS est connecté à Twitch

La connexion ne tourne que si au moins un des modules **Chat unifié**, **Statistiques live** ou **Gamebar** est chargé (règle : un module déchargé ne lance rien). Sinon le compte est « en pause ».

- Statistiques (viewers, followers, en direct ou non) : toutes les 30 secondes.
- Chat, follows, abonnements, raids, début et fin de stream : en temps réel (EventSub WebSocket).

## Répondre et modifier le live depuis le Studio

- **Chat** : un champ « Écrire sur Twitch… » apparaît sous le chat unifié dès que le compte est connecté. Entrée pour envoyer. Si Twitch refuse le message (mode abonnés, AutoMod, doublon), la raison s'affiche dans le bandeau.
- **Infos de diffusion** : panneau repliable au-dessus du chat. Titre (140 caractères), catégorie (tapez quelques lettres puis choisissez dans la liste) et langue, puis **Mettre à jour**. Les champs affichent ensuite ce que Twitch a réellement enregistré.

Les deux nécessitent leur module chargé (Chat unifié, Informations de diffusion) dans le Catalogue.

## Sous Linux (Kubuntu)

Le trousseau passe par le service Secret Service (KWallet sous KDE). Si KWallet est désactivé, LENS ne peut pas mémoriser la connexion et l'indique dans l'écran Comptes.
