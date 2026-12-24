# Codes de référence

Chaque bloc du code source porte un code `[XXX-NN]`. Cette page donne, pour chaque code : sa définition et un extrait du code d'origine.

---

## lens-core (`COR`)

### [COR-01] Longueurs maximales du texte externe
**Fichier** : `crates/lens-core/src/text.rs`
Limites appliquées aux pseudos, messages et titres venant des plateformes. Un texte plus long est coupé.
```rust
pub const MAX_USERNAME_CHARS: usize = 64;
pub const MAX_MESSAGE_CHARS: usize = 500;
pub const MAX_TITLE_CHARS: usize = 140;
```

### [COR-02] `ExternalText`
**Fichier** : `crates/lens-core/src/text.rs`
Type « enveloppe » (*newtype*) pour tout texte venant de l'extérieur. Tant qu'une valeur est un `ExternalText`, on sait qu'elle a été nettoyée. Elle doit toujours être affichée comme du texte brut, jamais comme du HTML.
```rust
pub struct ExternalText(String);
```

### [COR-03] Nettoyage du texte externe
**Fichier** : `crates/lens-core/src/text.rs`
Remplace les sauts de ligne et tabulations par des espaces, retire les caractères de contrôle et les caractères invisibles, enlève les espaces en bordure et coupe à la longueur maximale (en caractères, pas en octets, pour ne pas casser un « é »).
```rust
pub fn new(raw: &str, max_chars: usize) -> Self {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !is_invisible_format(*c))
        .collect();
```

### [COR-04] Caractères invisibles interdits
**Fichier** : `crates/lens-core/src/text.rs`
Caractères de largeur nulle et d'inversion de sens d'écriture (bidi). Ils servent à usurper un pseudo (`admin` affiché à l'envers) ou à cacher du texte.
```rust
fn is_invisible_format(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}
```

### [COR-05] Version du format de configuration
**Fichier** : `crates/lens-core/src/config.rs`
Numéro incrémenté quand le format change de façon incompatible.
```rust
pub const CONFIG_VERSION: u32 = 1;
```

### [COR-06] Erreurs de configuration
**Fichier** : `crates/lens-core/src/config.rs`
Fichier illisible, ou créé par une version plus récente de LENS. Dans ce dernier cas, on refuse sans réécrire le fichier, pour ne pas perdre les réglages.
```rust
pub enum ConfigError {
    Parse(#[from] serde_json::Error),
    TooRecent { found: u32, supported: u32 },
}
```

### [COR-07] `UserConfig`
**Fichier** : `crates/lens-core/src/config.rs`
Configuration utilisateur complète. `#[serde(default)]` : un champ absent du fichier prend sa valeur par défaut, un champ présent garde la valeur de l'utilisateur. C'est ce qui permet d'ajouter des options sans jamais écraser la configuration.
```rust
#[serde(default)]
pub struct UserConfig {
    pub version: u32,
    pub appearance: Appearance,
    pub modules: BTreeMap<String, ModuleConfig>,
}
```

### [COR-08] `Appearance`
**Fichier** : `crates/lens-core/src/config.rs`
Apparence : glassmorphisme (activé par défaut, désactivable), couleur d'accent, fond d'écran (un fond fourni ou `image`), nom de l'image copiée, et les trois réglages du verre : flou (0 à 40 px), opacité des panneaux (15 à 95 %), assombrissement du fond (0 à 85 %).
```rust
pub struct Appearance {
    pub glass: bool,
    pub accent: String,
    pub wallpaper: String,
    pub wallpaper_image: Option<String>,
    pub blur: f32,
    pub opacity: f32,
    pub dim: f32,
}
```

### [COR-55] `WALLPAPERS`
**Fichier** : `crates/lens-core/src/config.rs`
Fonds fournis avec LENS : `nebuleuse` (celui d'origine), `aurore`, `crepuscule`, `ardoise`. Ce sont des dégradés CSS, sans fichier image (`[APP-209]`).

### [COR-56] `Appearance::clamped`
**Fichier** : `crates/lens-core/src/config.rs`
Ramène chaque réglage dans ses bornes (une valeur non finie reprend sa valeur par défaut), remplace un fond inconnu par la Nébuleuse et oublie un nom d'image qui n'a pas la forme attendue. Appliqué au chargement de la configuration et à chaque enregistrement : une ancienne configuration se lit avec les valeurs par défaut.
```rust
self.blur = finite(self.blur, 22.0).clamp(0.0, 40.0);
self.opacity = finite(self.opacity, 0.48).clamp(0.15, 0.95);
self.dim = finite(self.dim, 0.0).clamp(0.0, 0.85);
```

### [COR-57] `is_wallpaper_file`
**Fichier** : `crates/lens-core/src/config.rs`
Un fond personnel s'appelle toujours `background-<chiffres>.<jpg|jpeg|png|webp|avif>`. Tout autre nom est refusé : la configuration ne peut pas faire lire un autre fichier (`../`, chemin absolu…).

### [COR-09] `ModuleConfig`
**Fichier** : `crates/lens-core/src/config.rs`
État mémorisé d'un module : chargé ou non (la « case »), et ses réglages.
```rust
pub struct ModuleConfig {
    pub loaded: bool,
    pub settings: serde_json::Value,
}
```

### [COR-10] Lecture de la configuration
**Fichier** : `crates/lens-core/src/config.rs`
Lit le JSON, refuse une configuration trop récente, sinon la met au format courant.
```rust
pub fn from_json(raw: &str) -> Result<Self, ConfigError> {
    let mut config: Self = serde_json::from_str(raw)?;
    if config.version > CONFIG_VERSION {
        return Err(ConfigError::TooRecent { .. });
    }
```

### [COR-11] Écriture de la configuration
**Fichier** : `crates/lens-core/src/config.rs`
Sérialise en JSON lisible (indenté).
```rust
pub fn to_json(&self) -> Result<String, ConfigError> {
    Ok(serde_json::to_string_pretty(self)?)
}
```

### [COR-12] `ExternalText` sérialisable
**Fichier** : `crates/lens-core/src/text.rs`
Un `ExternalText` s'envoie à l'interface comme une simple chaîne JSON. Il a déjà été nettoyé ; l'interface l'affiche avec `textContent`.
```rust
impl serde::Serialize for ExternalText {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}
```

### [COR-13] `PlatformsConfig`
**Fichier** : `crates/lens-core/src/config.rs`
Réglages non secrets des plateformes, stockés dans `config.json`. Les jetons, eux, ne passent jamais par ce fichier.
```rust
pub struct PlatformsConfig {
    pub twitch: TwitchConfig,
}
```

### [COR-14] `TwitchConfig`
**Fichier** : `crates/lens-core/src/config.rs`
Le Client ID de l'application Twitch de l'utilisateur. C'est un identifiant public, pas un secret.
```rust
pub struct TwitchConfig {
    pub client_id: String,
}
```

### [COR-15] Validation d'un Client ID
**Fichier** : `crates/lens-core/src/config.rs`
20 à 64 caractères, lettres et chiffres uniquement : tout le reste est refusé avant d'être enregistré ou envoyé.
```rust
pub fn is_valid_client_id(value: &str) -> bool {
    (20..=64).contains(&value.len()) && value.chars().all(|c| c.is_ascii_alphanumeric())
}
```

### [COR-16] `AudioConfig`
**Fichier** : `crates/lens-core/src/config.rs`
Entrées audio ajoutées par l'utilisateur (en plus de l'entrée par défaut) et réglages de chaque tranche.
```rust
pub struct AudioConfig {
    pub inputs: Vec<String>,
    pub strips: BTreeMap<String, StripConfig>,
}
```

### [COR-17] `StripConfig`
**Fichier** : `crates/lens-core/src/config.rs`
Fader (0–100), coupure, bus (un bit par bus : A1, A2, B1, B2) et rôle (`mic` ou `line`). Par défaut : position 0 dB, B1 + B2 (stream et enregistrement), Micro.
```rust
pub struct StripConfig { pub fader: u8, pub muted: bool, pub buses: u8, pub role: String }
```

---

### [COR-58] `AuraConfig`
**Fichier** : `crates/lens-core/src/config.rs`
Réglages du serveur Aura : activé ou non (non par défaut), port (4455 comme OBS, 1024 au minimum), ouvert au réseau local ou seulement à ce PC (par défaut).

### [COR-59] `REPLAY_SECONDS`
**Fichier** : `crates/lens-core/src/config.rs`
Durées de replay proposées : 15 s, 30 s, 1, 2, 3 ou 5 minutes (30 s par défaut). Une valeur inconnue dans la configuration revient à 30 s.

### [COR-61] `Hotkey`
**Fichier** : `crates/lens-core/src/config.rs`
Un raccourci global : une action et une combinaison de touches au format du greffon Tauri (`Control+Shift+KeyF`). Les actions fixes sont `stream`, `record`, `record-pause`, `replay`, `replay-save`, `transition`, `studio`, `preview`, `screenshot`, `draw-clear` ; s'y ajoutent `scene:<id>` et `mute:<piste>`. `clean_hotkeys` retire les entrées invalides, les combinaisons en double (sans tenir compte de la casse) et coupe à 128 raccourcis.
```rust
pub struct Hotkey { pub action: String, pub keys: String }
```
### [COR-60] `UpdatesConfig`
**Fichier** : `crates/lens-core/src/config.rs`
Vérifier les mises à jour au démarrage (oui par défaut) et version ignorée. Une version ignorée mal formée dans la configuration est oubliée.

### [COR-62] `DrawTool`
**Fichier** : `crates/lens-core/src/drawing.rs`
Outils de la Surface de dessin : stylo, surligneur, ligne, flèche, rectangle, texte. La gomme n'est pas un tracé : elle retire des tracés (`[COR-69]`).

### [COR-63] `Stroke`
**Fichier** : `crates/lens-core/src/drawing.rs`
Un tracé, en coordonnées du canevas logique 1920 × 1080 : il garde sa place quelle que soit la taille de la fenêtre ou de la sortie.
```rust
pub struct Stroke { pub id: u32, pub tool: DrawTool, pub color: [u8; 3], pub width: f32, pub points: Vec<[f32; 2]>, pub text: String }
```

### [COR-64] `Stroke::check`
**Fichier** : `crates/lens-core/src/drawing.rs`
Contrôle d'un tracé reçu de l'interface : nombre de points (4096 au plus), épaisseur de 1 à 64, coordonnées finies et ramenées près du canevas. Ligne, flèche et rectangle ne gardent que le premier et le dernier point. Le texte est nettoyé (espaces, caractères de contrôle) et limité à 200 caractères.

### [COR-65] `Stroke::segments`
**Fichier** : `crates/lens-core/src/drawing.rs`
Découpe un tracé en segments : quatre côtés pour le rectangle, la tige et les deux branches de la pointe pour la flèche. Le même découpage sert au dessin et à la gomme.

### [COR-66] `Stroke::text_size`
**Fichier** : `crates/lens-core/src/drawing.rs`
Taille du texte selon l'épaisseur choisie (six fois l'épaisseur, entre 18 et 160).

### [COR-67] `distance_to_segment`
**Fichier** : `crates/lens-core/src/drawing.rs`
Distance d'un point à un segment : sert à tracer les traits avec un bord lisse et à savoir ce que touche la gomme.

### [COR-68] `Drawing`
**Fichier** : `crates/lens-core/src/drawing.rs`
Les tracés en cours et un numéro de version qui change à chaque modification : le moteur ne redessine la couche que quand ce numéro change. Au-delà de 400 tracés, le plus ancien disparaît. Le dessin n'est pas sauvegardé : il vit le temps de la session.

### [COR-69] `Drawing::erase_at`
**Fichier** : `crates/lens-core/src/drawing.rs`
Gomme : retire tous les tracés touchés autour d'un point (le rayon s'ajoute à la demi-épaisseur du trait ; pour un texte, sa boîte).

### [COR-70] `ChatStyle`
**Fichier** : `crates/lens-core/src/chat_style.rs`
Réglages de la source « Chat à l'écran », repris de l'Overlay Builder du site : style (bulles ou liste), coin, couleurs de bordure, de bulle et de texte, cadre en verre, disparition et délai, nombre de messages, bots masqués, glow, reflet (aucun, couleur, RGB, intensité, vitesse), horodatage, mots trop longs coupés. Les valeurs par défaut sont celles du site. Une ancienne source sans ces réglages reçoit les valeurs par défaut (règle 5).

### [COR-71] `ChatStyle::validate`
**Fichier** : `crates/lens-core/src/chat_style.rs`
Refuse un style inconnu, une couleur mal écrite, un délai hors de 2 à 120 s, plus de 30 messages, une intensité hors de 10 à 100 % ou une vitesse hors de 2 à 12 s.

### [COR-72] `is_known_bot`
**Fichier** : `crates/lens-core/src/chat_style.rs`
Les bots connus du site (Nightbot, StreamElements, Streamlabs, Moobot…), sans tenir compte de la casse.

### [COR-73] `GamebarStyle`
**Fichier** : `crates/lens-core/src/chat_style.rs`
Réglages de la Gamebar, repris de « Stream Overlays » du site : modèle horizontal ou vertical, couleurs de bordure et de fond, opacité du fond, arrondi, badge LIVE, horloge, glow qui suit le son (bus suivi, intensité, réaction aux beats en dixièmes), reflet.

### [COR-74] `GamebarStyle::validate`
**Fichier** : `crates/lens-core/src/chat_style.rs`
Mêmes contrôles : modèle, reflet et bus connus, couleurs valides, réglages dans leurs bornes.

### [COR-75] `GlowFollower`
**Fichier** : `crates/lens-core/src/chat_style.rs`
Le calcul du glow du site, à l'identique : une moyenne lissée du niveau, plus un « coup » quand le niveau dépasse nettement cette moyenne (un beat). Sur le site, le niveau venait d'OBS par WebSocket (mot de passe à régler) ; dans LENS, il vient directement du bus choisi.
```rust
self.smooth = self.smooth * 0.85 + peak * 0.15;
let kick = (peak - self.smooth * 1.5).max(0.0).powf(1.65) * beat;
let pulse = (self.smooth * 0.3 + kick * 0.4).min(1.0);
```

## lens-audio (`AUD`)

### [AUD-01] `AudioError`
**Fichier** : `crates/lens-audio/src/lib.rs`
Erreurs audio, dont le refus de renvoyer le micro dans le casque.
```rust
pub enum AudioError { MicMonitorBlocked, Device(String), NotFound(String) }
```

### [AUD-02] Plage du fader
**Fichier** : `crates/lens-audio/src/dsp.rs`
De −60 dB à +12 dB ; position 84 ≈ 0 dB (gain unité) ; position 0 = coupé.
```rust
pub const MIN_DB: f32 = -60.0;
pub const MAX_DB: f32 = 12.0;
pub const FADER_UNITY: u8 = 84;
```

### [AUD-03] Position → décibels
**Fichier** : `crates/lens-audio/src/dsp.rs`
Échelle linéaire en dB entre 1 et 100, comme sur une table de mixage.
```rust
MIN_DB + f32::from(p - 1) * (MAX_DB - MIN_DB) / f32::from(FADER_MAX - 1)
```

### [AUD-04] Décibels → position
**Fichier** : `crates/lens-audio/src/dsp.rs`
Inverse de `[AUD-03]` (aller-retour testé).
```rust
pub fn db_to_fader(db: f32) -> u8
```

### [AUD-05] Gain et décibels
**Fichier** : `crates/lens-audio/src/dsp.rs`
`gain = 10^(dB/20)`. Le silence est plafondé à −100 dB pour l'affichage.
```rust
pub fn db_to_gain(db: f32) -> f32
pub fn gain_to_db(gain: f32) -> f32
```

### [AUD-06] Crête et RMS d'un bloc
**Fichier** : `crates/lens-audio/src/meter.rs`
Crête = plus grande valeur absolue ; RMS = racine de la moyenne des carrés (calculée en `f64`). Un échantillon corrompu (NaN, infini) compte comme 0.
```rust
pub fn block_levels(samples: &[f32]) -> (f32, f32)
```

### [AUD-07] `SharedLevels`
**Fichier** : `crates/lens-audio/src/meter.rs`
Niveaux partagés entre le thread audio et l'interface, **sans verrou** : deux entiers atomiques qui contiennent les bits d'un `f32`.
```rust
pub struct SharedLevels { peak: AtomicU32, rms: AtomicU32 }
```

### [AUD-08] `LevelReading`
**Fichier** : `crates/lens-audio/src/meter.rs`
Une lecture du vumètre, en dB.
```rust
pub struct LevelReading { pub peak_db: f32, pub rms_db: f32 }
```

### [AUD-09] Enregistrer un niveau
**Fichier** : `crates/lens-audio/src/meter.rs`
Garde le maximum depuis la dernière lecture. Astuce : pour des `f32` positifs, l'ordre de leurs bits est le même que l'ordre des nombres, donc `fetch_max` sur les bits marche.
```rust
self.peak.fetch_max(peak.max(0.0).to_bits(), Ordering::Relaxed);
```

### [AUD-10] Lire et remettre à zéro
**Fichier** : `crates/lens-audio/src/meter.rs`
L'interface lit ~15 fois par seconde ; chaque lecture remet le compteur à zéro (`swap`).
```rust
pub fn take(&self) -> LevelReading
```

### [AUD-11] `Loudness`
**Fichier** : `crates/lens-audio/src/meter.rs`
Mesure de sonie EBU R128 (crate `ebur128`), en LUFS. La cible courante pour le streaming est autour de −14 LUFS.
```rust
pub struct Loudness { inner: Mutex<Option<EbuR128>> }
```

### [AUD-12] Alimenter la mesure
**Fichier** : `crates/lens-audio/src/meter.rs`
Appelée depuis le thread audio avec `try_lock` : si l'interface lit au même moment, le bloc est sauté plutôt que de bloquer le son.
```rust
if let Ok(mut guard) = self.inner.try_lock()
```

### [AUD-13] Sonie momentanée
**Fichier** : `crates/lens-audio/src/meter.rs`
Sonie sur les 400 dernières millisecondes. `None` tant qu'il n'y a pas assez de son.
```rust
pub fn momentary(&self) -> Option<f64>
```

### [AUD-14] `Bus`
**Fichier** : `crates/lens-audio/src/mixer.rs`
A1, A2 : écoute (casque, enceintes). B1, B2 : sorties virtuelles (stream, enregistrement).
```rust
pub enum Bus { A1, A2, B1, B2 }
```

### [AUD-15] `BusSet`
**Fichier** : `crates/lens-audio/src/mixer.rs`
L'ensemble des bus d'une tranche, sur 4 bits.
```rust
pub struct BusSet(u8);
```

### [AUD-16] `ChannelRole`
**Fichier** : `crates/lens-audio/src/mixer.rs`
Rôle d'une tranche. Le rôle `Microphone` active la protection anti-retour.
```rust
pub enum ChannelRole { Microphone, Line, Desktop, Application, Aura }
```

### [AUD-17] `ChannelStrip`
**Fichier** : `crates/lens-audio/src/mixer.rs`
Une tranche du mélangeur. Les bus sont privés : on ne peut les changer que par `set_route` ou `restore`, qui appliquent la règle du micro.
```rust
pub struct ChannelStrip { pub id: String, pub role: ChannelRole, pub fader: u8, pub muted: bool, buses: BusSet }
```

### [AUD-18] Routage par défaut
**Fichier** : `crates/lens-audio/src/mixer.rs`
Micro → B1 + B2 seulement. Autres sources → A1 + B1 + B2.

### [AUD-19] Restauration depuis la configuration
**Fichier** : `crates/lens-audio/src/mixer.rs`
Même si `config.json` a été modifié à la main pour envoyer le micro vers A1, la règle est réappliquée au chargement.
```rust
self.buses = Self::allowed(self.role, BusSet::from_bits(bits));
```

### [AUD-20] Règle du micro
**Fichier** : `crates/lens-audio/src/mixer.rs`
Ta règle : le micro part vers le stream, jamais dans tes enceintes ou ton casque.
```rust
if on && bus.is_monitor() && self.role == ChannelRole::Microphone {
    return Err(AudioError::MicMonitorBlocked);
}
```

### [AUD-21] Mixage d'un bloc
**Fichier** : `crates/lens-audio/src/mixer.rs`
Additionne chaque entrée (× son gain) dans les bus où elle est routée. La règle du micro y est appliquée une seconde fois (défense en profondeur). Fonction pure, prête pour le moteur temps réel.
```rust
pub fn mix_block(strips: &[ChannelStrip], inputs: &[&[f32]], outputs: &mut [Vec<f32>; 4])
```

### [AUD-22] `DeviceInfo`
**Fichier** : `crates/lens-audio/src/devices.rs`
Nom, nombre de canaux, fréquence, périphérique par défaut ou non.

### [AUD-23] Liste des entrées
**Fichier** : `crates/lens-audio/src/devices.rs`
Via `cpal` (ALSA/PipeWire sous Linux, WASAPI sous Windows).
```rust
pub fn list_inputs() -> Vec<DeviceInfo>
```

### [AUD-24] Liste des sorties
**Fichier** : `crates/lens-audio/src/devices.rs`
Pour les bus A1/A2 (prochaine étape).
```rust
pub fn list_outputs() -> Vec<DeviceInfo>
```

### [AUD-25] `InputCapture`
**Fichier** : `crates/lens-audio/src/devices.rs`
Une capture en cours. Le flux `cpal` vit dans son propre thread (il ne peut pas changer de thread sur toutes les plateformes). Supprimer la capture (`Drop`) arrête le flux et attend la fin du thread.
```rust
impl Drop for InputCapture {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
```

### [AUD-26] Démarrer une capture
**Fichier** : `crates/lens-audio/src/devices.rs`
Ouvre le périphérique demandé (ou celui par défaut) dans son format natif, attend que le flux ait vraiment démarré, et renvoie l'erreur sinon.
```rust
pub fn start(name: Option<&str>) -> Result<Self, AudioError>
```

### [AUD-27] Flux d'entrée générique
**Fichier** : `crates/lens-audio/src/devices.rs`
Un seul code pour `f32`, `i16`, `u16` et `i32` : chaque échantillon est converti en `f32`. Le tampon est réutilisé d'un bloc à l'autre (pas d'allocation dans le thread audio une fois lancé).
```rust
buffer.clear();
buffer.extend(data.iter().map(|s| s.to_sample::<f32>()));
```

### [AUD-28] Rôle d'une entrée
**Fichier** : `crates/lens-audio/src/mixer.rs`
Seuls deux rôles se choisissent pour une entrée réelle : `mic` (Micro) et `line` (Ligne : platine, synthé, console). Tout autre texte est refusé.
```rust
pub fn input_role(key: &str) -> Option<Self>
```

### [AUD-29] Changer de rôle
**Fichier** : `crates/lens-audio/src/mixer.rs`
Repasser une entrée en Micro coupe aussitôt ses envois vers A1/A2 : la règle « le micro ne revient jamais dans le casque » tient même après un changement.
```rust
pub fn set_role(&mut self, role: ChannelRole) {
    self.role = role;
    self.buses = Self::allowed(role, self.buses);
}
```

### [AUD-30] `Resampler`
**Fichier** : `crates/lens-audio/src/resample.rs`
Convertit un flux de n'importe quelle fréquence et nombre de canaux vers le format du moteur (48 kHz stéréo), et inversement vers une sortie. Interpolation linéaire : simple, sans dépendance, suffisante pour l'écoute. Mono → copié sur les deux côtés ; plus de 2 canaux → les deux premiers.

### [AUD-31] Conversion d'un bloc
**Fichier** : `crates/lens-audio/src/resample.rs`
Garde entre deux appels la position fractionnaire et la dernière image : les blocs s'enchaînent sans clic et sans dérive (testé : 100 blocs à 44,1 kHz donnent bien ~48 000 images). Aucune allocation : appelée depuis le thread audio.

### [AUD-32] `SampleRing`
**Fichier** : `crates/lens-audio/src/ring.rs`
Tampon entre un fil qui produit (capture, moteur) et un fil qui consomme (moteur, sortie). Taille bornée, compteurs de débordements et de manques.

### [AUD-33] Ajout
**Fichier** : `crates/lens-audio/src/ring.rs`
Si le tampon est plein, on jette le plus ancien (toujours par paires d'échantillons pour garder gauche/droite alignés).

### [AUD-34] Lecture simple
**Fichier** : `crates/lens-audio/src/ring.rs`
Ce qui manque est complété par du silence.

### [AUD-35] Rattrapage de latence
**Fichier** : `crates/lens-audio/src/ring.rs`
Jette l'excédent pour revenir à une latence courte : les horloges de deux cartes son ne battent jamais exactement à la même vitesse, sans ça le retard grandirait sans fin.

### [AUD-36] `OutputPlayback`
**Fichier** : `crates/lens-audio/src/devices.rs`
Sortie vers une carte son (casque), dans son propre thread comme la capture. Convertit du format du moteur vers celui de la carte.

### [AUD-37] Remplissage de la sortie
**Fichier** : `crates/lens-audio/src/devices.rs`
La carte demande N échantillons à son rythme : on lit des blocs de 10 ms dans le tampon A1, on les convertit, et le surplus est gardé pour la demande suivante.

### [AUD-38] `EngineInput`
**Fichier** : `crates/lens-audio/src/engine.rs`
Une entrée du moteur : son identifiant (celui de la tranche) et son tampon de capture.

### [AUD-39] `MixEngine`
**Fichier** : `crates/lens-audio/src/engine.rs`
Le moteur de mixage à 48 kHz : un thread qui, toutes les 10 ms, lit chaque entrée, mélange vers A1, A2, B1, B2 (`[AUD-21]`, donc avec la règle du micro), mesure chaque bus et envoie A1 au casque.

### [AUD-40] Mise à jour du routage
**Fichier** : `crates/lens-audio/src/engine.rs`
Remplace la liste des entrées et des tranches (fader, muet, bus, rôle). Appelé à chaque réglage dans le mélangeur.

### [AUD-41] Choix de la sortie casque
**Fichier** : `crates/lens-audio/src/engine.rs`
`None` : écoute coupée. `Some(None)` : sortie par défaut. `Some(Some(nom))` : sortie précise.
```rust
pub fn set_monitor(&mut self, device: Option<Option<&str>>) -> Result<(), AudioError>
```

### [AUD-42] Boucle du moteur
**Fichier** : `crates/lens-audio/src/engine.rs`
Cadence fixe de 10 ms calée sur une échéance (pas de dérive si un tour prend du retard). Si le système a gelé plus de 100 ms, on repart de maintenant au lieu d'enchaîner des tours en rafale.

### [AUD-43] Lecture avec préchargement
**Fichier** : `crates/lens-audio/src/ring.rs`
On attend 30 ms d'avance avant de lire ; après un manque, on attend à nouveau 30 ms. Les cartes son livrent par paquets irréguliers : sans cette avance, le casque entendait des trous de 10 ms (mesuré : 20 trous en 4 s avant, aucun en 11 s après).

### [AUD-44] `SystemSource`
**Fichier** : `crates/lens-audio/src/system.rs`
Entrée « système » du mélangeur : **Son du PC** (tout ce que l'ordinateur joue) ou **une application** désignée par le nom de son exécutable. Identifiants dans la config : `systeme:bureau` et `systeme:app:<exécutable>`. On garde le nom de l'exécutable et pas un numéro de processus : l'entrée retrouve l'appli après un redémarrage de celle-ci ou du PC.
```rust
pub enum SystemSource { Desktop, App(String) }
```

### [AUD-45] `exe_name` et `same_exe`
**Fichier** : `crates/lens-audio/src/system.rs`
Un chemin choisi avec « Parcourir… » est réduit au nom du fichier (`C:\…\Spotify.exe` → `Spotify.exe`). La comparaison ignore la casse et l'extension `.exe` : `spotify` et `Spotify.exe` désignent la même appli, sous Windows comme sous Linux.

### [AUD-46] `running_apps`
**Fichier** : `crates/lens-audio/src/system.rs`
Applications qui ont un flux audio ouvert. Windows : sessions audio de chaque sortie (WASAPI), reliées à leur processus. Linux : flux de lecture de PipeWire/PulseAudio (`pactl -f json list sink-inputs`). LENS lui-même est exclu.

### [AUD-47] `InputCapture::system`
**Fichier** : `crates/lens-audio/src/system.rs`
Même interface qu'une entrée micro (anneau d'échantillons, vumètre, LUFS) : le reste du mélangeur ne voit pas la différence. Un fil lit le son en 48 kHz stéréo ; si l'appli n'est pas lancée ou se ferme, il réessaie chaque seconde, sans erreur affichée.

### [AUD-48] Linux : son du PC
**Fichier** : `crates/lens-audio/src/system.rs`
`parec` (paquet `pulseaudio-utils`, présent avec PipeWire) lit le « moniteur » de la sortie par défaut, c'est-à-dire ce que tu entends.
```rust
"--device", "@DEFAULT_MONITOR@", "--format=float32le", "--rate=48000", "--channels=2"
```

### [AUD-49] Linux : son d'une application
**Fichier** : `crates/lens-audio/src/system.rs`
PipeWire ne sait pas isoler une appli sans aide. LENS crée une sortie virtuelle `lens_app_<nom>` (null-sink), la renvoie vers tes enceintes (loopback : tu continues d'entendre l'appli), puis toutes les 2 s déplace les flux de l'appli vers cette sortie et capte son moniteur. Fermer l'entrée ou LENS retire la sortie virtuelle ; les flux reviennent seuls sur la sortie par défaut. Une sortie laissée par un plantage est nettoyée au lancement suivant.

### [AUD-50] Windows : capture par processus
**Fichier** : `crates/lens-audio/src/system.rs`
Windows 10 (2004) et 11 savent capter le son d'un processus et de ses enfants (« process loopback », crate `wasapi`). Pour une appli, LENS prend le processus racine qui porte ce nom. Pour **Son du PC**, il capte tout **sauf LENS** : ce que tu écoutes dans le casque via LENS ne revient pas dans le stream.

### [AUD-51] Pas de retour en écoute pour le son du PC
**Fichier** : `crates/lens-audio/src/mixer.rs`
Son du PC et applications sont déjà dans tes enceintes : les envoyer aussi sur A1/A2 doublerait le son, et sous Linux créerait un larsen (la sortie captée rejouerait sa propre capture). Comme le micro, ces entrées sont bloquées sur A1/A2 ; elles partent par défaut sur B1 et B2.

### [AUD-52] `mix_where`
**Fichier** : `crates/lens-audio/src/mixer.rs`
Mélange d'un seul bus en ne gardant que certains rôles. Sert à fabriquer la piste « micros seuls » de l'enregistrement.

### [AUD-53] `AudioTap` (robinet de sortie)
**Fichier** : `crates/lens-audio/src/engine.rs`
Toutes les 10 ms, le moteur écrit 8 canaux entrelacés dans chaque robinet ouvert : B1 (stream), B2 (enregistrement), micros seuls de B2, B2 sans les micros. Chaque diffusion ou enregistrement a son propre robinet ; un robinet abandonné est oublié tout seul. Plafond : 1 s, au-delà les plus anciens échantillons partent.
```rust
[b1_l, b1_r, b2_l, b2_r, micros_l, micros_r, b2_l - micros_l, b2_r - micros_r]
```

### [AUD-54] `MixEngine::tap`
**Fichier** : `crates/lens-audio/src/engine.rs`
Ouvre un robinet. Tant qu'aucun n'est ouvert, le moteur ne calcule pas les pistes en plus.

### [AUD-55] `blast_exe`
**Fichier** : `crates/lens-audio/src/system.rs`
Trouve l'exécutable de BLAST Broadcaster parmi les applications qui jouent du son (`BLAST Broadcaster.exe` sous Windows, `blast-broadcaster` sous Linux, sans tenir compte de la casse). Si BLAST n'est pas lancé, renvoie le nom habituel : LENS l'attend et le capte dès qu'il démarre.

### [AUD-56] `Scope`
**Fichier** : `crates/lens-audio/src/analysis.rs`
La « lunette » du Moniteur visuel : garde les 2048 dernières trames stéréo d'un seul bus, celui qu'on regarde. Personne ne regarde : rien n'est copié.
```rust
pub struct Scope { bus: AtomicUsize, samples: Mutex<VecDeque<f32>> }
```

### [AUD-57] `Scope::push`
**Fichier** : `crates/lens-audio/src/analysis.rs`
Appelé par le moteur à chaque bloc de 10 ms : ajoute le bloc du bus regardé (du silence si le bus est vide) et oublie le plus ancien au-delà de 2048 trames.

### [AUD-58] `fft`
**Fichier** : `crates/lens-audio/src/analysis.rs`
Transformée de Fourier rapide (radix 2, sur place), écrite à la main pour ne pas ajouter de dépendance : on réordonne les échantillons (inversion des bits), puis on combine par paires de plus en plus grandes.

### [AUD-59] `spectrum`
**Fichier** : `crates/lens-audio/src/analysis.rs`
Spectre en 48 bandes réparties en échelle logarithmique de 20 Hz à 20 kHz (comme l'oreille : autant de place pour 20-200 Hz que pour 2-20 kHz). Fenêtre de Hann pour éviter les « bavures » aux bords, valeur la plus forte de chaque bande, en dB (plancher −90 dB).

### [AUD-60] `goniometer`
**Fichier** : `crates/lens-audio/src/analysis.rs`
Points du goniomètre : chaque trame devient un point (x = côté, L − R ; y = milieu, L + R), 512 points au plus. Un son mono fait un trait vertical, un son très large une boule, une opposition de phase un trait horizontal.

### [AUD-61] `correlation`
**Fichier** : `crates/lens-audio/src/analysis.rs`
Corrélation de phase de −1 à +1 : +1 mono, autour de 0 stéréo très large, négatif = un canal est inversé (le son disparaît quand on le passe en mono). Silence : 0.
```rust
(lr / (ll * rr).sqrt()).clamp(-1.0, 1.0)
```

### [AUD-62] `MixEngine::bus_peak`
**Fichier** : `crates/lens-audio/src/engine.rs`
Dernière crête d'un bus (bloc de 10 ms), lue sans verrou et sans remettre à zéro les vumètres. Sert au glow de la Gamebar.

### [AUD-63] `pipewire::available`
**Fichier** : `crates/lens-audio/src/pipewire.rs`
Vérifie une fois que `pw-record`, `pw-link` et `pw-dump` répondent. Si la capture PipeWire meurt dans les deux secondes qui suivent son lancement, elle est marquée en panne jusqu'au redémarrage de LENS et la capture repasse par `parec`.

### [AUD-64] `pipewire::record_args`
**Fichier** : `crates/lens-audio/src/pipewire.rs`
Arguments de `pw-record` pour « Son du PC » : nœud `lens_son_du_pc`, sans branchement automatique (`--target 0`, `node.autoconnect = false`), 48 kHz stéréo en flottants, sortie sur stdout. Rien n'est changé dans la configuration audio du système.
```rust
"--target", "0", "--rate", "48000", "--channels", "2", "--format", "f32", "--latency", "20ms", "-P", &props, "-",
```

### [AUD-65] `pipewire::plan_links`
**Fichier** : `crates/lens-audio/src/pipewire.rs`
Lit la sortie JSON de `pw-dump` et liste les branchements à créer : chaque port de sortie d'un flux `Stream/Output/Audio` vers l'entrée gauche/droite du nœud de LENS, sauf les flux du processus LENS lui-même (repérés par `application.process.id`) et les branchements déjà présents. Une sortie mono va vers les deux côtés.

### [AUD-66] `pipewire::skip_wav_header`
**Fichier** : `crates/lens-audio/src/pipewire.rs`
Selon la version de PipeWire, `pw-record` vers stdout écrit un en-tête WAV ou des échantillons bruts. Renvoie où commencent les échantillons (après le bloc `data`), 0 sans en-tête, ou rien tant que l'en-tête n'est pas complet.

### [AUD-67] `PwDesktop`
**Fichier** : `crates/lens-audio/src/pipewire.rs`
Lecteur « Son du PC » par PipeWire. Un fil lit `pw-record`, la lecture attend au plus 100 ms ; chaque seconde, les nouvelles applications sont branchées (`pw-dump` puis `pw-link`). Si LENS s'arrête, même brutalement, `pw-record` se termine, son nœud disparaît et ses branchements avec lui.

### [AUD-68] `desktop_excludes_self`
**Fichier** : `crates/lens-audio/src/system.rs`
Indique si « Son du PC » exclut le son de LENS : toujours sous Windows, sous Linux quand la capture PipeWire est disponible.

### [COR-18] `OutputConfig`
**Fichier** : `crates/lens-core/src/config.rs`
Réglages de diffusion non secrets : service, serveur, sources, résolution, images/s, encodeur, débits, dossier d'enregistrement, chemin de FFmpeg. Par défaut : Twitch, 1920×1080, 60 i/s, 6 000 kb/s, encodeur automatique, AAC 160 kb/s.

### [COR-19] Migration de la configuration de diffusion
**Fichier** : `crates/lens-core/src/config.rs`
Passe de l'ancien format (un seul champ `server`) au nouveau : une adresse par service (`servers`) et la liste des destinations cochées (`targets`). Une ancienne configuration est reprise telle quelle, rien n'est perdu (règle 5). Si aucune destination n'est cochée, le service affiché devient la destination. La source vidéo est toujours la scène active : l'ancien choix « Mire de test / Écran entier » des Paramètres est retiré, ce qui est envoyé suit la scène choisie dans le Studio.
```rust
pub fn normalized(mut self) -> Self {
    let legacy = self.server.trim().to_owned();
    if !legacy.is_empty() && !self.servers.contains_key(&self.service) {
        self.servers.insert(self.service.clone(), legacy);
    }
    self.server.clear();
    if self.targets.is_empty() {
        self.targets.push(self.service.clone());
    }
    ...
    self.video_source = "scene".to_owned();
    self
}
```

### [COR-20] `MonitorConfig`
**Fichier** : `crates/lens-core/src/config.rs`
Écoute du bus A1 : activée ou non, et nom de la sortie (vide = sortie par défaut du système).

### [COR-21] `SceneError`
**Fichier** : `crates/lens-core/src/scenes.rs`
Erreurs des scènes et sources, en français, affichées telles quelles dans le bandeau : nom vide ou en double, élément introuvable, dernière scène, limite, valeur invalide, source verrouillée.

### [COR-22] `SourceKind`
**Fichier** : `crates/lens-core/src/scenes.rs`
Les types de sources et leurs réglages : écran, fenêtre, webcam, image, média, couleur, texte, module (Gamebar, Input Display, chat à l'écran). Enregistré en JSON avec un champ `type`.

### [COR-23] Vérification des propriétés
**Fichier** : `crates/lens-core/src/scenes.rs`
Chaque réglage est borné : couleur `#rrggbb`, tailles 1–8192, texte ≤ 2000 caractères, chemins ≤ 1024, pas de caractères de contrôle, module connu uniquement.

### [COR-24] `FilterKind`
**Fichier** : `crates/lens-core/src/scenes.rs`
Filtres disponibles : correction des couleurs, incrustation (fond vert), rogner, netteté, défilement, opacité, découpe en bandes (nombre, orientation, mouvement, vitesse, décalage, formes aléatoires) glitch (intensité, fréquence, blocs, décalage RVB, bruit, lignes de balayage) et look photo (12 ambiances façon application photo, avec grain, vignettage, délavé, température). La découpe en bandes peut aussi colorer ses bandes avec un de ces looks (toutes, une sur deux, au hasard, en dégradé). Les deux derniers ont une « graine » : même graine = même découpe aléatoire, pour retrouver un rendu.

### [COR-25] Paramètres d'un filtre
**Fichier** : `crates/lens-core/src/scenes.rs`
Pour chaque filtre : la liste de ses réglages avec minimum, maximum et valeur par défaut, ou une liste de choix (`choices`, valeur arrondie à l'entier : 0 = premier choix). L'interface construit ses curseurs à partir de cette table et le cœur refuse toute valeur hors limites.

### [COR-26] `Filter`
**Fichier** : `crates/lens-core/src/scenes.rs`
Un filtre posé sur une source : type, nom, activé ou non, valeurs.

### [COR-27] `Source`
**Fichier** : `crates/lens-core/src/scenes.rs`
Une source : nom unique, type et réglages, filtres. Une même source peut apparaître dans plusieurs scènes (référence), comme dans OBS.

### [COR-28] `BlendMode` et `ScaleFilter`
**Fichier** : `crates/lens-core/src/scenes.rs`
Mode de fusion (normal, addition, soustraction, écran, produit, éclaircir, obscurcir) et filtre de mise à l'échelle (auto, point, bilinéaire, bicubique, Lanczos, zone) d'un élément de scène.

### [COR-29] `Transform`
**Fichier** : `crates/lens-core/src/scenes.rs`
Position, taille, rotation, retournements et rognage d'un élément, en pixels du programme (1920 × 1080). Valeurs vérifiées : nombres finis, taille ≥ 1, rognage positif.

### [COR-30] `SceneItem`
**Fichier** : `crates/lens-core/src/scenes.rs`
La présence d'une source dans une scène : visible, verrouillée, transformation, fusion, mise à l'échelle. Le premier de la liste est au premier plan.

### [COR-31] `Scene`
**Fichier** : `crates/lens-core/src/scenes.rs`
Une scène : nom unique, éléments, filtres de scène (réservés pour le compositeur).

### [COR-32] `Order`
**Fichier** : `crates/lens-core/src/scenes.rs`
Monter, descendre, tout en haut, tout en bas : utilisé pour les scènes, les éléments et les filtres.

### [COR-33] `TransformAction`
**Fichier** : `crates/lens-core/src/scenes.rs`
Les raccourcis du menu « Transformer » : réinitialiser, rotations, retournements, ajuster / étirer / centrer à l'écran.

### [COR-34] `SceneOp`
**Fichier** : `crates/lens-core/src/scenes.rs`
Toutes les modifications possibles, sous forme d'une liste fermée. L'interface envoie une opération, le cœur la vérifie et l'applique : rien d'autre ne peut modifier les scènes.

### [COR-35] `SceneCollection`
**Fichier** : `crates/lens-core/src/scenes.rs`
Toutes les scènes et sources, la scène active et le prochain identifiant. Par défaut : une scène « Scène 1 » vide.

### [COR-36] Réparation au chargement
**Fichier** : `crates/lens-core/src/scenes.rs`
Une configuration abîmée ou modifiée à la main est corrigée : éléments qui pointent vers une source disparue retirés, scène active valide, compteur d'identifiants toujours au-dessus des identifiants existants.

### [COR-37] Application d'une opération
**Fichier** : `crates/lens-core/src/scenes.rs`
Vérifie puis applique. Points notables : un nom est unique sans tenir compte des majuscules ; supprimer le dernier élément qui utilise une source supprime la source ; dupliquer une scène garde des références vers les mêmes sources ; « Coller (dupliquer) » crée une vraie copie nommée « Nom 2 » ; un élément verrouillé ne peut être ni déplacé, ni transformé, ni supprimé.

### [COR-38] Transformations rapides
**Fichier** : `crates/lens-core/src/scenes.rs`
« Ajuster à l'écran » garde les proportions et centre ; « Étirer » remplit tout le programme ; les rotations restent entre 0 et 360°.

---

### [AUD-69] Protocole audio Aura
**Fichier** : `crates/lens-audio/src/aura.rs`
Port 4460 et constantes du canal audio Aura de BLAST : signatures `BLAU` (BLAST) et `BLAC` (LENS), version 1, format 16 bits, types de trames (1 audio, 2 titre), trame de 4 Mo au plus, titre de 200 caractères au plus, 3 s de délai.
```rust
pub const AURA_AUDIO_PORT: u16 = 4460;
```

### [AUD-70] Mot de passe et titre partagés
**Fichier** : `crates/lens-audio/src/aura.rs`
Le mot de passe Aura (posé par l'application) et le dernier titre reçu de BLAST, partagés entre le fil de réception et l'affichage.

### [AUD-71] `set_aura_password`
**Fichier** : `crates/lens-audio/src/aura.rs`
Donne au canal audio le mot de passe Aura de LENS, lu dans le trousseau juste avant d'ouvrir une source Aura.

### [AUD-72] `aura_now_playing`
**Fichier** : `crates/lens-audio/src/aura.rs`
Titre en cours envoyé par BLAST, sans caractères de contrôle, vide quand la source est coupée.

### [AUD-73] `valid_host`
**Fichier** : `crates/lens-audio/src/aura.rs`
Adresse de poste acceptée : lettres, chiffres, points, tirets et deux-points (IPv6), 253 caractères au plus.

### [AUD-74] `AuraReader`
**Fichier** : `crates/lens-audio/src/aura.rs`
Connexion au BLAST, format (flottant 32 bits sur ce PC, entier 16 bits en réseau), rééchantillonneur vers le moteur (`[AUD-30]`) et son en attente.

### [AUD-75] Connexion à BLAST
**Fichier** : `crates/lens-audio/src/aura.rs`
Lit l'accueil de BLAST (signature, format, canaux, fréquence, défi), répond avec SHA-256(défi ‖ mot de passe) : le mot de passe ne circule jamais. Une réponse non nulle de BLAST signifie un mot de passe refusé.
```rust
let mut h = Sha256::new();
h.update(&hello[12..28]);
h.update(password.as_bytes());
```

### [AUD-76] Lecture du son Aura
**Fichier** : `crates/lens-audio/src/aura.rs`
Lit les trames jusqu'à avoir du son : les trames audio sont converties et rééchantillonnées, les trames titre mettent à jour `[AUD-72]`. Une erreur de lecture rend la main au fil de capture, qui se reconnecte (`[AUD-47]`).

### [AUD-77] Source « BLAST (Aura) »
**Fichier** : `crates/lens-audio/src/system.rs`
Variante `SystemSource::Aura` : `systeme:aura` pour BLAST sur ce PC (127.0.0.1:4460), `systeme:aura:adresse:port` pour un autre poste. L'adresse est vérifiée par `[AUD-73]`.

### [AUD-78] Ouverture d'une source système
**Fichier** : `crates/lens-audio/src/system.rs`
Une source Aura s'ouvre par `[AUD-75]` sur tous les systèmes ; les autres passent par la capture propre au système.

## lens-render (`RND`)

Le compositeur : il assemble les sources de la scène active en une seule image, sur la carte graphique (wgpu : Vulkan sous Linux, DirectX 12 sous Windows). Les effets sont écrits en WGSL dans `compose.wgsl`, de zéro.

### [RND-01] `Canvas`
**Fichier** : `crates/lens-render/src/params.rs`
Taille de l'image produite (celle de la sortie : 1920 × 1080, 1280 × 720…). Les positions des sources restent exprimées en 1920 × 1080 : le shader reçoit toujours ce repère « logique », et la scène s'adapte toute seule à la définition de sortie.

### [RND-02] Zone de texture lue
**Fichier** : `crates/lens-render/src/params.rs`
Additionne le rognage de la transformation et celui du filtre « Rogner », et le convertit en coordonnées de texture (0 à 1).

### [RND-03] Paramètres d'un élément pour le shader
**Fichier** : `crates/lens-render/src/params.rs`
Tout ce que le shader doit savoir sur un élément, rangé en 16 groupes de 4 nombres (256 octets) : rectangle, temps, zone de texture, rotation et retournements, opacité, puis les réglages de chaque filtre actif et des « interrupteurs » qui disent lesquels appliquer. Un filtre désactivé est ignoré ; plusieurs « Opacité » se multiplient.

### [RND-04] `Frame`
**Fichier** : `crates/lens-render/src/gpu.rs`
Une image finie, en RVBA 8 bits, prête à être envoyée à FFmpeg.

### [RND-05] `Compositor`
**Fichier** : `crates/lens-render/src/gpu.rs`
Garde la carte graphique, un pipeline par mode de fusion, l'image du programme et les textures des sources.

### [RND-06] Modes de fusion
**Fichier** : `crates/lens-render/src/gpu.rs`
Le shader rend des couleurs « prémultipliées » (couleur × opacité) ; chaque mode est alors une simple règle de mélange de la carte : normal, addition, soustraction, écran, produit, éclaircir (max), obscurcir (min).

### [RND-07] Démarrage du compositeur
**Fichier** : `crates/lens-render/src/gpu.rs`
Choisit la carte la plus performante, compile le shader et prépare les pipelines. Sans carte graphique utilisable, renvoie une erreur claire (aucun plantage).

### [RND-08] Envoi d'une image de source
**Fichier** : `crates/lens-render/src/gpu.rs`
Copie une image (couleur, fichier, capture) dans une texture de la carte. La texture est réutilisée tant que la taille ne change pas : pour une capture vidéo, on ne fait que la mettre à jour.

### [RND-09] Rendu d'une scène
**Fichier** : `crates/lens-render/src/gpu.rs`
Fond noir, puis les éléments visibles du bas vers le haut de la liste (le premier de la liste est au premier plan), chacun avec son mode de fusion. L'image est ensuite relue depuis la carte.

### [RND-10] `RenderError`
**Fichier** : `crates/lens-render/src/lib.rs`

### [RND-11] Couleur `#rrggbb`
### [RND-12] Source couleur
**Fichier** : `crates/lens-render/src/sources.rs`
Une petite texture 4 × 4 de la couleur, étirée par la transformation.

### [RND-13] Source image
**Fichier** : `crates/lens-render/src/sources.rs`
PNG ou JPEG, 8192 px de côté au maximum (la taille est vérifiée avant de décoder).

### [RND-14] Police du système
**Fichier** : `crates/lens-render/src/draw.rs`
LENS n'embarque pas de police : il prend DejaVu Sans, Noto Sans ou Liberation Sans sous Linux, Segoe UI ou Arial sous Windows. Chargée une seule fois. Sans police trouvée, le texte n'est simplement pas dessiné.

### [RND-15] `Canvas2D`
**Fichier** : `crates/lens-render/src/draw.rs`
Petite surface de dessin en mémoire (RVBA) pour fabriquer les textes et les modules, envoyée ensuite à la carte graphique comme une image.

### [RND-16] Rectangle arrondi
### [RND-17] Texte
**Fichier** : `crates/lens-render/src/draw.rs`
Lettres dessinées par `fontdue` et gardées en cache (4096 au plus), mélangées avec la transparence.

### [RND-18] Largeur d'un texte
### [RND-19] Retour à la ligne
**Fichier** : `crates/lens-render/src/draw.rs`
Coupe aux espaces pour tenir dans la largeur ; respecte les retours à la ligne voulus.

### [RND-20] `ChatLine`
**Fichier** : `crates/lens-render/src/overlay.rs`
Un message du chat : pseudo, couleur du pseudo, texte, heure d'arrivée (`at_ms`, pour l'apparition et la disparition) et heure affichée (`clock`, pour l'horodatage).

### [RND-21] `OverlayData`
**Fichier** : `crates/lens-render/src/overlay.rs`
Ce que les modules affichent : en direct ou non, durée, spectateurs, followers, activité récente, derniers messages, date et heure locales, et l'heure exacte (`now_ms`) qui sert aux animations. Le moteur de rendu ne connaît pas les plateformes : l'application lui donne ces données toutes prêtes.

### [RND-22] Source texte
**Fichier** : `crates/lens-render/src/overlay.rs`
Le texte est dessiné à la taille réelle de son cadre (pas d'étirement) et revient à la ligne.

### [RND-23] Gamebar (retiré)
Remplacé par `[RND-63]`, repris du modèle web « Stream Overlays ».

### [RND-24] Chat à l'écran (retiré)
Remplacé par `[RND-60]`, repris du modèle web « Overlay Builder ».

### [RND-25] Encadré d'information
**Fichier** : `crates/lens-render/src/overlay.rs`
Utilisé pour un module déchargé ou pas encore disponible (Input Display).

### [RND-26] Rendu des scènes imbriquées
**Fichier** : `crates/lens-render/src/gpu.rs`
Chaque scène imbriquée est d'abord dessinée dans sa propre texture (taille de la sortie, fond transparent), puis cette texture sert de source à la scène parente, avec position, filtres et mode de fusion comme n'importe quelle source. Tout se fait dans un seul passage sur la carte graphique.
```rust
for (source, child) in scenes.nested_order(root) {
    self.ensure_scene_target(source);
    let draws = self.draws(child_scene, &scenes.sources, time);
    self.pass(&mut encoder, &view, &draws, wgpu::Color::TRANSPARENT);
}
```

### [RND-28] Largeur des touches (retiré)
Remplacé par les tailles en unités de `[INP-09]`.

### [RND-29] `render_input`
**Fichier** : `crates/lens-render/src/input.rs`
Dessine l'Input Display sur fond transparent, comme l'outil d'origine : chaque touche a son propre fond (couleur **Fond**), un liseré léger et son texte (couleur **Texte**). Touche appuyée : couleur de son groupe, sinon couleur **Appui** ; une touche d'un groupe est teintée de sa couleur même au repos ; le texte passe en sombre sur une couleur claire. Touches décoratives (non lues) en gris. La souris se place à droite du clavier, ou seule en grand avec le format Souris. Le dessin garde ses proportions et se centre dans la source.

### [RND-31] Dessin de la manette
**Fichier** : `crates/lens-render/src/input.rs`
Disposition reprise de l'outil d'origine : gâchettes et boutons de tranche en haut (une jauge sous la gâchette suit sa course), croix à gauche, Select/Start au centre, boutons de face à droite avec leurs couleurs (Xbox : A vert, B rouge, X bleu, Y jaune ; PlayStation : × bleu, ○ rouge, □ rose, △ vert ; Switch : X bleu, A rouge, B jaune, Y vert), sticks en bas qui se déplacent avec la position réelle. « Aucune manette détectée » si rien n'est branché.


### [RND-34] `render_preview` (aperçu du mode studio)
**Fichier** : `crates/lens-render/src/gpu.rs`
Dessine une autre scène que le programme dans une petite cible de 640 × 360, créée au premier besoin. Comme les positions sont en canevas logique 1920 × 1080, la même scène se dessine à n'importe quelle taille sans rien recalculer. Les cibles d'image (grande et petite) partagent le même code : `Target`.

### [RND-35] `render_transition`
**Fichier** : `crates/lens-render/src/gpu.rs`
Pendant une transition, les deux scènes (celle qui part et celle qui arrive) sont dessinées chacune dans sa propre texture, puis posées l'une sur l'autre comme deux sources plein écran, avec une opacité ou un décalage qui dépendent de l'avancement (0 → 1).

### [RND-36] `Transition` et `transition_layers`
**Fichier** : `crates/lens-render/src/gpu.rs`
Quatre transitions : **Coupe** (instantanée), **Fondu** (la nouvelle scène apparaît par-dessus), **Fondu au noir** (l'ancienne s'éteint jusqu'au noir, puis la nouvelle s'allume), **Glissement** (la nouvelle pousse l'ancienne vers la gauche). `transition_layers` donne, pour un avancement, la position et l'opacité des deux couches ; c'est une fonction pure, testée sur la carte graphique.
```rust
Transition::Black => [(LAYER_FROM, 0.0, (1.0 - p * 2.0).max(0.0)), (LAYER_TO, 0.0, (p * 2.0 - 1.0).max(0.0))],
```

### [RND-37] `root_draws` (filtres de la scène à l'antenne)
**Fichier** : `crates/lens-render/src/gpu.rs`
Sans filtre de scène, rien ne change : les sources sont dessinées directement. Avec des filtres, la scène est d'abord dessinée dans sa propre texture, puis posée en plein écran avec ses filtres (un seul passage de plus). Une scène imbriquée garde ses filtres là où on l'utilise : ils s'appliquent avant ceux de la source qui la contient. Pendant une transition, chaque scène garde aussi les siens. Les textures internes (scènes en transition, scène filtrée, aperçu studio) ne sont plus libérées à chaque image.
### [RND-38] `Planar`
**Fichier** : `crates/lens-render/src/readout.rs`
Image NV12 lue sur la carte : le plan Y (une valeur par pixel) suivi du plan UV entrelacé (une paire pour chaque bloc de 2×2 pixels). 1,5 octet par pixel au lieu de 4 en RGBA.

### [RND-39] `Readout`
**Fichier** : `crates/lens-render/src/readout.rs` et `readout.wgsl`
Sorties de l'image du programme, calculées sur la carte graphique à partir de la cible principale :
- **NV12 (BT.709, plage TV)** pour FFmpeg : `fs_y` écrit la luminance de chaque pixel, `fs_uv` lit la moyenne de chaque bloc 2×2 (un seul échantillon filtré au coin commun des 4 pixels) et écrit Cb/Cr.
- **Aperçu réduit** (`fs_down`) : 4 échantillons filtrés par pixel, ce qui fait une vraie moyenne même en divisant la taille par 3.
Les textures et le tampon de lecture sont gardés tant que la taille ne change pas.
```wgsl
let y = dot(c, vec3(KR, KG, KB));
return vec4(16.0 / 255.0 + y * 219.0 / 255.0, 0.0, 0.0, 1.0);
```

### [RND-40] `Readout::encode`
**Fichier** : `crates/lens-render/src/readout.rs`
Ajoute à l'encodeur de l'image les passes NV12 et/ou aperçu, puis les copies vers un des deux tampons de lecture (`[RND-49]`). Tout part dans **une seule soumission** avec le dessin de la scène.

### [RND-41] `Readout::read`
**Fichier** : `crates/lens-render/src/readout.rs`
Lance la lecture des tampons remplis à cette image. Sans différé, attend la carte (une seule fois pour NV12 et aperçu) et rend l'image qui vient d'être calculée ; en différé (`[RND-51]`), rend l'image précédente. Retire le bourrage de fin de ligne imposé par la carte (lignes alignées sur 256 octets).

### [RND-42] `ProgramView`
**Fichier** : `crates/lens-render/src/gpu.rs`
Ce qui est à l'antenne : une scène, ou une transition entre deux scènes avec sa progression.

### [RND-43] Réserve de tampons uniformes
**Fichier** : `crates/lens-render/src/gpu.rs`
Les paramètres de chaque source dessinée (position, filtres…) vont dans des tampons réutilisés d'une image à l'autre au lieu d'être créés et détruits à chaque image (1 024 au plus en réserve). Les vidéos I420 gardent de même leur tampon de taille et leur groupe de liaison tant que leur définition ne change pas. Le périphérique est demandé avec `MemoryHints::MemoryUsage` : l'allocateur réserve des blocs plus petits et la mémoire vidéo occupée reste plus basse.
```rust
let buffer = self.uniforms[self.next_uniform].clone();
self.next_uniform += 1;
self.queue.write_buffer(&buffer, 0, bytes);
```

### [RND-44] `Compositor::program`
**Fichier** : `crates/lens-render/src/gpu.rs`
Dessine l'image du programme (scène ou transition) et renvoie, au choix, l'image NV12 pour l'encodage et l'aperçu réduit pour l'interface, en une seule soumission et une seule attente. NV12 seulement si la largeur et la hauteur sont paires ; sinon le moteur repasse par `render` en RGBA.
```rust
self.compose(&mut encoder, scenes, view, time);
self.readout.encode((&self.device, &self.queue), &mut encoder, &self.target.view, (w, h), nv12, preview);
self.submit(encoder);
self.readout.read(&self.device, nv12, preview.is_some())
```

### [RND-45] `render_drawing`
**Fichier** : `crates/lens-render/src/sketch.rs`
Dessine les tracés sur une image transparente à la taille de sortie. Le surligneur est trois fois plus large et à 40 % d'opacité ; le texte a une ombre légère pour rester lisible sur un fond clair.

### [RND-46] `stroke_segments`
**Fichier** : `crates/lens-render/src/sketch.rs`
Un trait est d'abord calculé dans un masque (la couverture la plus forte gagne), puis posé en une fois. Sans ça, les segments qui se chevauchent au sein d'un même trait s'additionneraient et le surligneur ferait des taches plus foncées à chaque virage.
```rust
if cov > mask[i] { mask[i] = cov; }
```

### [RND-47] `Compositor::set_overlay`
**Fichier** : `crates/lens-render/src/gpu.rs`
Envoie la couche de dessin à la carte graphique (ou la retire avec `None`). Elle est rangée parmi les textures réservées, que le ménage des sources ne touche pas.

### [RND-48] `overlay_pass`
**Fichier** : `crates/lens-render/src/gpu.rs`
Pose la couche de dessin par-dessus le programme, après la scène ou la transition, sans effacer ce qui est dessous (`LoadOp::Load`). Le dessin reste donc en place pendant un changement de scène, et il est dans le stream, l'enregistrement et le replay.

### [RND-49] `Output` à deux tampons
**Fichier** : `crates/lens-render/src/readout.rs`
Chaque sortie lue (NV12 pour le stream, petite image pour l'aperçu) a deux tampons de lecture et la liste de ceux qui attendent la carte graphique. Pendant que la carte remplit l'un, on lit l'autre.

### [RND-50] `Output::take`
**Fichier** : `crates/lens-render/src/readout.rs`
Récupère l'image la plus ancienne en attente. En mode différé, on n'attend que l'image précédente (normalement déjà prête) ; l'image en cours de calcul reste à la carte.

### [RND-51] `Compositor::set_pipelined`
**Fichier** : `crates/lens-render/src/gpu.rs`
Active la lecture en différé : `program` rend l'image N et renvoie l'image N − 1 (rien à la toute première). Le processeur n'attend plus la carte à chaque image ; en échange, une image de retard (16 ms à 60 i/s), invisible à l'œil et sans effet sur la synchro du son.

### [RND-52] `rainbow`
**Fichier** : `crates/lens-render/src/fx.rs`
Couleur du dégradé RGB à une position de 0 à 1 : les mêmes sept couleurs que le site (rose, orange, jaune, vert, cyan, violet, retour au rose), mélangées en douceur.

### [RND-53] `RefletLook`
**Fichier** : `crates/lens-render/src/fx.rs`
Le reflet sous un cadre, comme sur le site : aucun, une couleur, ou RGB animé (le dégradé fait quatre fois la largeur et défile, un tour en 2 à 12 s). L'intensité va de 10 à 100 %. Une couleur de reflet vide prend la couleur de bordure.

### [RND-54] `halo_below` / `edge`
**Fichier** : `crates/lens-render/src/fx.rs`
Le reflet en deux parties : une tache floue en ovale sous le cadre (dessinée avant lui, donc derrière) et un liseré de 2 px sur le bas du cadre (dessiné après). Opacités reprises du site : 0,85 × intensité pour le halo, 0,4 + intensité pour le liseré.

### [RND-55] `glow`
**Fichier** : `crates/lens-render/src/fx.rs`
Halo lumineux autour d'un cadre arrondi, seulement à l'extérieur : l'intérieur reste de la couleur du cadre. La lumière décroît avec la distance au bord.
```rust
let t = 1.0 - (d.max(0.0) / spread);
c.blend(px, py, [cr, cg, cb, 255], alpha * t * t);
```

### [RND-56] `ChatLook`
**Fichier** : `crates/lens-render/src/chat.rs`
Les réglages du chat (`[COR-70]`) traduits pour le dessin : couleurs lues, coin, délai de disparition en secondes (ou aucun).

### [RND-57] Messages visibles
**Fichier** : `crates/lens-render/src/chat.rs`
Du plus récent au plus ancien : bots retirés si demandé, messages trop vieux retirés (délai + 0,4 s de fondu), puis le nombre maximum de messages.

### [RND-58] `chat_tick`
**Fichier** : `crates/lens-render/src/chat.rs`
Indique au moteur quand redessiner le chat. Pendant une animation (arrivée, glow, fondu de sortie, reflet RGB), la valeur change 30 fois par seconde ; le reste du temps, elle ne bouge que si le nombre de messages visibles change. Un chat calme ne coûte donc rien.

### [RND-59] `wrap_after`
**Fichier** : `crates/lens-render/src/chat.rs`
Coupe le texte d'un message en lignes, la première commençant après le pseudo. Avec « Couper les mots trop longs », un mot plus large que la bulle est coupé en morceaux (l'équivalent de `word-break: break-all` du site) au lieu de déborder.

### [RND-60] `render_chat`
**Fichier** : `crates/lens-render/src/chat.rs`
Le chat du modèle web : bulles (bordure de couleur à gauche) ou liste (simple trait entre les messages), dans un des quatre coins, cadre en verre autour, horodatage en petit, glow pendant 0,8 s à l'arrivée, apparition en glissant (0,25 s) et fondu de sortie (0,4 s), reflet sous chaque message. Les tailles suivent celles du site (13 px pour un cadre de 380 px), mises à l'échelle du cadre de la source. Le plus récent est toujours en bas.

### [RND-61] `GamebarLook`
**Fichier** : `crates/lens-render/src/gamebar.rs`
Les réglages de la Gamebar (`[COR-73]`) traduits pour le dessin.

### [RND-62] `gamebar_tick`
**Fichier** : `crates/lens-render/src/gamebar.rs`
Quand redessiner la Gamebar : 15 fois par seconde si le point LIVE pulse ou si le reflet RGB défile, et dès que le glow change d'un dixième.

### [RND-63] `render_gamebar`
**Fichier** : `crates/lens-render/src/gamebar.rs`
Les deux modèles du site. Horizontal : date | heure, viewers, followers, derniers événements, badge LIVE et durée. Vertical : trois cartes « En direct » (viewers en grand, followers, date et heure, badge LIVE), « Activité récente » et « Durée du stream ». Cadres en verre (fond et opacité réglables, bordure blanche à 10 %, arrondi), glow autour des cadres, reflet dessous. Une marge est gardée autour quand le glow ou le reflet est actif, pour qu'ils ne soient pas coupés au bord de la source.

### [RND-30] `InputLook`
**Fichier** : `crates/lens-render/src/input.rs`
Les réglages de `[COR-44]` traduits pour le dessin (couleurs en RVB, format, disposition). Si une touche est dans plusieurs groupes, le dernier l'emporte (l'interface l'empêche de toute façon).

### [RND-27] `upload_i420` (vidéo en YUV)
**Fichiers** : `crates/lens-render/src/gpu.rs`, `crates/lens-render/src/yuv.wgsl`
Les vidéos et webcams arrivent en YUV 4:2:0 (le format natif des vidéos) au lieu de RVBA : 1,5 octet par pixel au lieu de 4, et FFmpeg n'a plus à convertir les couleurs sur le processeur. Les trois plans sont posés tels quels dans une texture 8 bits, puis une petite passe sur la carte graphique les convertit en RVBA (matrice BT.709, plage TV) dans la texture de la source, qui se compose ensuite comme les autres.
```wgsl
let luma = byte_at(y * w + x);
let cb = byte_at(w * h + ci);
let cr = byte_at(w * h + (w * h) / 4u + ci);
```
FFmpeg ne touche pas aux couleurs (une conversion de matrice doublait son travail) : la carte graphique applique BT.709 plage TV, la norme des vidéos HD ; une vieille vidéo SD (BT.601) peut avoir des couleurs très légèrement décalées.

Mesuré sur une vidéo 1080p30 en boucle, sortie 720p, FFmpeg seul : 3,4 s de processeur pour 8 s de vidéo avant (RVBA, 60 i/s forcés), 1,7 s après (YUV, cadence d'origine), sans compter le décodage par la carte graphique ; et 2,7 fois moins de données à copier ensuite côté LENS.

### Effets du shader (`compose.wgsl`)
Ordre d'application : d'abord ce qui déplace l'image (défilement, découpe en bandes, glitch) et la netteté au moment de lire la source ; puis les filtres de couleur — incrustation, correction des couleurs, look photo — **dans l'ordre de la liste des filtres** (boutons ↑ / ↓ de la fenêtre Filtres) ; enfin le look des bandes et l'opacité.

### [RND-32] Ordre des filtres de couleur
**Fichiers** : `crates/lens-render/src/params.rs`, `crates/lens-render/src/compose.wgsl`
Chaque filtre de couleur actif reçoit son rang dans la liste (0, 1, 2) dans le vecteur `order` ; le shader fait trois tours et, à chaque tour, applique celui dont c'est le rang. Exemple : un look noir et blanc placé avant l'incrustation fond vert rend l'incrustation impossible (le vert a disparu) ; placé après, il ne touche que le résultat.
```wgsl
for (var step = 0; step < 3; step = step + 1) {
    if (it.flags.y > 0.5 && i32(it.order.x + 0.5) == step) { … incrustation … }
    …
}
```

### [RND-33] Netteté
**Fichier** : `crates/lens-render/src/compose.wgsl`
Masque de netteté classique : on ajoute à chaque pixel la différence entre lui et ses 4 voisins (haut, bas, gauche, droite), multipliée par l'intensité (0 à 1, 0,08 par défaut comme OBS). Les contours ressortent, les zones unies ne changent pas. Appliquée à la lecture de la source, donc avant les couleurs.
```wgsl
return vec4(base.rgb + (base.rgb * 4.0 - n.rgb) * k, base.a);
```
- **Découpe en bandes** : les bandes se décalent (aléatoirement si « immobiles », en mouvement sinon), avec espace et formes aléatoires ; le look est appliqué selon la répartition choisie. Option **Bords** : « Sans bord » fait reboucler l'image (ce qui sort d'un côté revient de l'autre, aucun vide) ; « Butée » fait aller-retour chaque bande entre −décalage et +décalage (onde triangulaire), le vide apparaît au bord.
```wgsl
let tri = 1.0 - abs(fract(time * speed / amp * 0.25) * 4.0 - 2.0);
shift = dir * amp * tri;
```
- **Glitch** : à chaque « tic » (fréquence), des lignes de blocs se décalent, les canaux rouge et bleu s'écartent, plus du bruit et des lignes de balayage.
- **Incrustation** : distance de teinte à la couleur de clé, adoucie par le lissage ; le débordement désature les bords.
- **Look photo** : 11 ambiances calculées (pas de fichier LUT), plus grain animé, vignettage, délavé et température.
- Filtres de scène : voir `[COR-47]` et `[RND-37]`.

### [COR-39] Taille par défaut d'une source
**Fichier** : `crates/lens-core/src/scenes.rs`
Une capture ou une image occupe tout l'écran ; un texte, la Gamebar, le chat ou l'Input Display arrivent à une taille et une place raisonnables (Gamebar en bas, chat à droite).

### [COR-40] Scène dans une scène
**Fichier** : `crates/lens-core/src/scenes.rs`
Une scène peut être ajoutée comme source d'une autre (type `SourceKind::Scene`), comme dans OBS : par exemple une scène « Caméra » avec ses effets, réutilisée partout. Une seule source par scène imbriquée : la rajouter ailleurs crée une référence, donc modifier la scène « Caméra » la modifie partout. `contains_scene` refuse les boucles (une scène qui se contiendrait, directement ou par un détour) avec l'erreur `Cycle`. Supprimer une scène retire aussi ses apparitions dans les autres.
```rust
fn check_nesting(&self, into: u32, source: u32) -> Result<(), SceneError> {
    if let Some(Source { kind: SourceKind::Scene { scene }, .. }) = self.source(source)
        && self.contains_scene(*scene, into)
    {
        return Err(SceneError::Cycle);
    }
    Ok(())
}
```

### [COR-41] `nested_order`
**Fichier** : `crates/lens-core/src/scenes.rs`
Liste des scènes imbriquées visibles à dessiner avant la scène principale, les plus profondes d'abord (profondeur limitée à `MAX_NESTING` = 8). Le compositeur s'en sert pour savoir dans quel ordre préparer les images.

### [COR-43] Style d'un module (ancien)
**Fichier** : `crates/lens-core/src/scenes.rs`
Ancien champ `style` (`azerty`, `qwerty`, `manette`) de la première version de l'Input Display. Il reste lu pour les anciennes configurations, puis converti dans `input` par `normalized` (voir `[COR-44]`) et vidé.

### [COR-44] `InputStyle` et `KeyGroup`
**Fichier** : `crates/lens-core/src/scenes.rs`
Réglages d'une source Input Display, gardés dans la configuration de la scène : format, disposition, modèle de manette, couleurs **Fond** (`key_color`), **Texte** (`text_color`) et **Appui** (`accent`), souris affichée ou non, et jusqu'à 6 groupes de couleurs (`MAX_KEY_GROUPS`), chacun avec sa couleur et ses touches (identifiants de `[INP-01]` et `[INP-02]`). Tout est vérifié à l'enregistrement : valeurs connues, couleurs `#rrggbb`, identifiants courts en lettres et chiffres seulement.
```rust
pub struct InputStyle { pub format: String, pub layout: String, pub accent: String, pub key_color: String, pub text_color: String, pub pad: String, pub hide_mouse: bool, pub groups: Vec<KeyGroup> }
```


### [COR-45] `TransitionConfig`
**Fichier** : `crates/lens-core/src/scenes.rs`
Transition utilisée à chaque changement de scène : type (`cut`, `fade`, `black`, `slide`) et durée en millisecondes (0 à 5000, 300 par défaut, en fondu). Gardée avec les scènes ; une valeur invalide revient au défaut au chargement.

### [COR-46] Mode studio
**Fichier** : `crates/lens-core/src/scenes.rs`
Deux scènes : `active` (à l'antenne) et `preview` (celle qu'on prépare). En mode studio, cliquer une scène la met en aperçu sans toucher au direct, et `TakePreview` l'envoie à l'antenne. L'aperçu reste sur la même scène après la transition (comme OBS par défaut). Une scène supprimée qui était en aperçu est remplacée par celle à l'antenne.

### [COR-47] Filtres de scène
**Fichier** : `crates/lens-core/src/scenes.rs`
Une scène a ses propres filtres, comme une source. Scènes et sources partagent le même compteur d'identifiants, donc les opérations de filtres existantes (`add_filter`, `toggle_filter`, `move_filter`…) visent indifféremment une source ou une scène : `filters_mut` cherche d'abord une source, puis une scène. Menu clic droit d'une scène › **Filtres**.
```rust
fn filters_mut(&mut self, id: u32) -> Result<&mut Vec<Filter>, SceneError>
```
### [COR-48] `Group`
**Fichier** : `crates/lens-core/src/groups.rs`
Groupe de sources dans une scène : nom (unique dans la scène), visible, verrouillé, replié dans la liste. Chaque élément de scène porte `group: Option<u32>` ; la scène garde ses groupes dans `groups`. Les membres d'un groupe sont toujours côte à côte dans la liste des éléments.
```rust
pub struct Group {
    pub id: u32,
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub collapsed: bool,
}
```

### [COR-49] Visibilité et verrou effectifs
**Fichier** : `crates/lens-core/src/groups.rs`
`shown` : un élément est dessiné s'il est visible **et** que son groupe l'est. `is_locked` : un élément est verrouillé s'il l'est lui-même **ou** si son groupe l'est. Le moteur (`[COR-42]`, compositeur) et les opérations de suppression ou de transformation passent par ces deux fonctions. `group_bounds` donne le rectangle qui englobe les membres.
```rust
pub fn shown(&self, item: &SceneItem) -> bool {
    item.visible
        && item
            .group
            .and_then(|g| self.group(g))
            .is_none_or(|g| g.visible)
}
```

### [COR-50] `regroup`
**Fichier** : `crates/lens-core/src/groups.rs`
Remet les membres de chaque groupe côte à côte, à la place du premier membre, sans changer l'ordre du reste. Efface les références à un groupe disparu et supprime les groupes vides. Appelé après chaque opération qui peut casser cet ordre, et au chargement de la configuration (`[COR-36]`).

### [COR-51] Ordre par blocs
**Fichier** : `crates/lens-core/src/groups.rs`
La liste est vue comme une suite de blocs (une source seule ou un groupe entier). Monter ou descendre une source hors groupe saute un groupe d'un coup ; une source dans un groupe ne bouge qu'à l'intérieur de son groupe ; un groupe se déplace en bloc (`move_group`).
```rust
None => {
    if let Some(index) = blocks.iter().position(|b| b[0].id == item) {
        reorder(&mut blocks, index, order);
    }
}
```

### [COR-52] Transformer un groupe
**Fichier** : `crates/lens-core/src/groups.rs`
Le rectangle englobant passe de `from` à `target` : chaque membre est déplacé et agrandi dans les mêmes proportions. Refusé si le groupe ou l'un de ses membres est verrouillé ; chaque nouvelle transformation est validée avant d'appliquer quoi que ce soit.
```rust
x: target.x + (t.x - from.x) * sx,
width: (t.width * sx).max(1.0),
```

### [COR-53] `GroupOp`
**Fichier** : `crates/lens-core/src/groups.rs`
Opérations sur les groupes : `group_items`, `ungroup`, `remove_group` (supprime aussi son contenu), `rename_group`, `set_group_visible`, `set_group_locked`, `set_group_collapsed`, `move_group`, `set_item_group` (entrer dans un groupe ou en sortir), `transform_group`. Elles arrivent par le même JSON que les autres (`{"op": "...", ...}`) : `SceneOp::Group` est une variante `#[serde(untagged)]`.

### [COR-54] `apply_group`
**Fichier** : `crates/lens-core/src/groups.rs`
Applique une `GroupOp` à la collection. Dupliquer une scène (`[COR-37]`) donne aussi de nouveaux identifiants à ses groupes.

### [COR-42] `visible_items`
**Fichier** : `crates/lens-core/src/scenes.rs`
Tous les éléments visibles de la scène active, y compris ceux des scènes imbriquées : ce sont les sources à capturer. Une source masquée ou dans une scène imbriquée masquée ne démarre rien.

---

## lens-output (`OUT`)

### [OUT-01] `OutputError`
**Fichier** : `crates/lens-output/src/lib.rs`
Erreurs de diffusion avec des messages en français prêts à afficher (FFmpeg absent, réseau, refus du serveur, TLS, adresse, clé…).

### [OUT-02] `Service`
**Fichier** : `crates/lens-output/src/service.rs`
Twitch, YouTube (RTMPS), Kick, Personnalisé.
```rust
pub enum Service { Twitch, YouTube, Kick, Custom }
```

### [OUT-03] Serveurs par défaut
**Fichier** : `crates/lens-output/src/service.rs`
Twitch : serveur automatique `rtmp://live.twitch.tv/app` (Twitch choisit le meilleur point d'entrée). YouTube : RTMPS sur le port 443. Kick et Personnalisé : l'adresse vient de ton tableau de bord.
```rust
Service::Twitch => Some("rtmp://live.twitch.tv/app"),
Service::YouTube => Some("rtmps://a.rtmps.youtube.com:443/live2"),
```

### [OUT-04] Validation d'une adresse de serveur
**Fichier** : `crates/lens-output/src/service.rs`
`rtmp://` ou `rtmps://` uniquement, 512 caractères max, aucun espace, guillemet ou antislash (rien qui puisse casser une commande), serveur non vide.
```rust
pub fn validate_server_url(url: &str) -> Result<(), OutputError>
```

### [OUT-05] Validation d'une clé de stream
**Fichier** : `crates/lens-output/src/service.rs`
1 à 256 caractères ASCII visibles (les `?bandwidthtest=true` de Twitch passent).
```rust
key.chars().all(|c| c.is_ascii_graphic())
```

### [OUT-06] Clé masquée
**Fichier** : `crates/lens-output/src/service.rs`
Seuls les 4 derniers caractères s'affichent : `••••••••abcd`.

### [OUT-07] `StreamKeyVault`
**Fichier** : `crates/lens-output/src/vault.rs`
Une clé de stream par service dans le trousseau du système (`stream-key-twitch`, `stream-key-youtube`…). Jamais dans `config.json`.
```rust
keyring::Entry::new(VAULT_SERVICE, &format!("stream-key-{}", service.key()))
```

### [OUT-08] `FlvTag`
**Fichier** : `crates/lens-output/src/flv.rs`
Un bloc du flux FLV produit par FFmpeg : type (8 audio, 9 vidéo, 18 métadonnées), horodatage en ms, données.

### [OUT-09] `FlvReader`
**Fichier** : `crates/lens-output/src/flv.rs`
Lit le flux FLV sur la sortie de FFmpeg. Refuse un flux qui ne commence pas par `FLV` et tout bloc de plus de 16 Mo.

### [OUT-10] Lecture d'un bloc
**Fichier** : `crates/lens-output/src/flv.rs`
Taille sur 3 octets, horodatage sur 3 octets + 1 octet d'extension (placé en tête : c'est ainsi que le format FLV encode les durées de plus de 4 h 39).
```rust
let timestamp = u32::from_be_bytes([head[7], head[4], head[5], head[6]]);
```

### [OUT-11] `RtmpTarget`
**Fichier** : `crates/lens-output/src/rtmp.rs`
Adresse découpée : TLS ou non, serveur, port, application, `tcUrl`.

### [OUT-12] Découpage d'une adresse
**Fichier** : `crates/lens-output/src/rtmp.rs`
Port par défaut 1935 (RTMP) ou 443 (RTMPS). Le `/` final des adresses Kick est ignoré. Une adresse sans application est refusée.
```rust
None => (authority, if tls { 443 } else { 1935 }),
```

### [OUT-13] `NetStats`
**Fichier** : `crates/lens-output/src/rtmp.rs`
Compteurs sans verrou : octets envoyés, temps passé bloqué à écrire sur le réseau (→ CONG), dernier horodatage, connecté ou non.

### [OUT-14] Connexion TCP / TLS
**Fichier** : `crates/lens-output/src/rtmp.rs`
10 s pour se connecter, 15 s de délai de lecture/écriture, `nodelay` (pas de regroupement des petits paquets). RTMPS : TLS du système (OpenSSL sous Linux, SChannel sous Windows), certificat vérifié.

### [OUT-15] Poignée de main RTMP
**Fichier** : `crates/lens-output/src/rtmp.rs`
Échange C0/C1/C2 ↔ S0/S1/S2 via `rml_rtmp`. Les octets reçus en trop sont transmis à la session.

### [OUT-16] Attente d'une réponse du serveur
**Fichier** : `crates/lens-output/src/rtmp.rs`
Attend l'acceptation (connexion puis publication) ; un `onStatus` d'erreur (ex. `NetStream.Publish.BadName` = clé refusée) devient un message clair.

### [OUT-17] Publication
**Fichier** : `crates/lens-output/src/rtmp.rs`
`connect` → `createStream` → `publish` avec la clé. LENS ne s'abonne au flux qu'une fois la publication acceptée : rien ne s'accumule pendant la connexion, donc aucune rafale envoyée d'un coup au démarrage (Twitch Inspector la signalait comme « unstable »). Ensuite, chaque bloc FLV audio/vidéo est envoyé avec son horodatage. Entre deux blocs, LENS lit sans attendre les messages du serveur (accusés de réception, ping). **La clé n'existe qu'en mémoire, dans ce thread.**
```rust
FlvTag::VIDEO => p.session.publish_video_data(Bytes::from(tag.data), ts, false),
FlvTag::AUDIO => p.session.publish_audio_data(Bytes::from(tag.data), ts, false),
```

### [OUT-18] `Encoder`
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
NVENC, Quick Sync, AMF, VA-API, x264, dans cet ordre de préférence (GPU d'abord).

### [OUT-19] `VideoSource`
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Mire de test ou écran entier, en attendant le vrai rendu des scènes (`lens-render`).

### [OUT-20] `AudioSource`
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Micro par défaut (sous Windows, son nom est nécessaire), bip de test, silence.

### [OUT-21] `TargetOs`
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Linux ou Windows : permet de tester les deux constructions de commande sur n'importe quelle machine.

### [OUT-22] `EncodeSettings`
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Résolution, images/s, débits, encodeur, sources.

### [OUT-23] `Sink`
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Tuyau vers LENS (diffusion) ou fichier MKV (enregistrement).

### [OUT-24] Arguments FFmpeg
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Construit la commande : progression sur `stderr`, sources, mise à l'échelle, débit constant (`-b:v = -maxrate = -bufsize`, tampon d'une seconde comme OBS : un tampon plus grand laisse passer des pointes que Twitch signale comme débit trop élevé), image clé toutes les 2 s (exigé par Twitch), AAC 48 kHz stéréo, sortie FLV sur `pipe:1`. **Aucune adresse ni clé dans les arguments** (testé).
```rust
push(&mut a, &["-b:v", &kbps, "-maxrate", &kbps, "-bufsize", &buf, "-g", &gop, "-keyint_min", &gop]);
```

### [OUT-25] `FfProgress`
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Images, images/s, débit de l'encodeur, images dupliquées/perdues, vitesse, durée.

### [OUT-26] Lecture de la progression
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Lit les lignes `clé=valeur` de `-progress`. `None` = ce n'est pas une ligne de progression (donc un message d'erreur à garder).

### [OUT-27] `FfmpegInfo`
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Chemin et version de FFmpeg trouvés.

### [OUT-28] Trouver FFmpeg
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Ordre : chemin indiqué dans les Paramètres, puis à côté de `lens(.exe)`, puis le `PATH`. Sous Windows, aucune fenêtre de console ne s'ouvre (`CREATE_NO_WINDOW`).

### [OUT-29] Détecter les encodeurs
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Chaque encodeur est réellement essayé sur 5 images noires : un encodeur listé par FFmpeg mais sans la carte graphique correspondante est écarté.

### [OUT-30] État partagé d'une sortie
**Fichier** : `crates/lens-output/src/pipeline.rs`
Progression, 20 dernières lignes de journal de FFmpeg, erreur, fin, demande d'arrêt, statistiques réseau.

### [OUT-31] `JobSnapshot`
**Fichier** : `crates/lens-output/src/pipeline.rs`
Photo de l'état d'une sortie, lue chaque seconde pour la Status Bar.

### [OUT-32] `OutputJob`
**Fichier** : `crates/lens-output/src/pipeline.rs`
Une diffusion ou un enregistrement en cours : le processus FFmpeg et ses threads. Le supprimer arrête FFmpeg.

### [OUT-33] Démarrer une diffusion
**Fichier** : `crates/lens-output/src/pipeline.rs`
FFmpeg encode vers sa sortie standard ; un thread lit ce flux et le publie (`[OUT-17]`). Si la publication échoue, FFmpeg est arrêté et l'erreur gardée ; si FFmpeg s'arrête tout seul, sa dernière ligne de journal devient l'erreur.

### [OUT-34] Démarrer un enregistrement
**Fichier** : `crates/lens-output/src/pipeline.rs`
FFmpeg écrit directement le fichier MKV (format qui reste lisible même si l'enregistrement est coupé brutalement).

### [OUT-35] Photo de l'état
**Fichier** : `crates/lens-output/src/pipeline.rs`
```rust
pub fn snapshot(&self) -> JobSnapshot
```

### [OUT-36] Arrêt propre
**Fichier** : `crates/lens-output/src/pipeline.rs`
Envoie `q` à FFmpeg (il termine proprement le fichier ou le flux), attend 5 s maximum, puis force l'arrêt.

### [OUT-37] En-tête de codec FLV
**Fichier** : `crates/lens-output/src/flv.rs`
Reconnaît les deux paquets « mode d'emploi » du flux (paramètres H.264 et AAC). Un serveur RTMP en a besoin avant toute image : on les garde de côté pour les renvoyer à chaque (re)connexion.
```rust
pub fn is_sequence_header(&self) -> bool
```

### [OUT-38] Image clé
**Fichier** : `crates/lens-output/src/flv.rs`
Une image clé se décode seule. Après une connexion ou une perte de paquets, on attend la suivante avant d'envoyer la vidéo, sinon le spectateur verrait des artefacts.
```rust
pub fn is_keyframe(&self) -> bool { self.kind == TagKind::Video && self.data.first().is_some_and(|b| b >> 4 == 1) }
```

### [OUT-39] `Subscription`
**Fichier** : `crates/lens-output/src/hub.rs`
Ce que reçoit une destination : les en-têtes déjà connus, un canal de paquets et un compteur de paquets perdus (destination trop lente).

### [OUT-40] `TagHub`
**Fichier** : `crates/lens-output/src/hub.rs`
Le « répartiteur » : un seul encodage FFmpeg, distribué à plusieurs destinations. C'est ce qui permet la multi-diffusion sans encoder deux fois.

### [OUT-41] Distribution d'un paquet
**Fichier** : `crates/lens-output/src/hub.rs`
Mémorise les en-têtes, puis envoie à chaque abonné sans jamais attendre (`try_send`) : une destination lente perd des paquets mais ne ralentit pas les autres. Les abonnés partis sont retirés.

### [OUT-42] Abonnement
**Fichier** : `crates/lens-output/src/hub.rs`
Crée un canal borné (600 paquets ≈ quelques secondes) et le remplit avec les en-têtes déjà vus.

### [OUT-43] Fermeture
**Fichier** : `crates/lens-output/src/hub.rs`
Vide la liste des abonnés : leurs canaux se ferment et les threads de publication s'arrêtent.

### [OUT-44] Publication avec reconnexion
**Fichier** : `crates/lens-output/src/rtmp.rs`
Boucle autour de `[OUT-17]` : si la connexion tombe, on réessaie après 5, 5, 10, 10 puis 30 s, tant que le stream n'est pas arrêté. Chaque tentative incrémente `reconnects` et garde le dernier message d'erreur pour l'interface. Les horodatages sont recalés à chaque session pour que le serveur reparte de zéro proprement.
```rust
pub fn publish_loop(target: &RtmpTarget, stream_key: &str, hub: &TagHub, stats: &Arc<NetStats>, stop: &AtomicBool)
```

### [OUT-47] Capture d'écran Windows par la carte graphique
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Vérifie si FFmpeg contient le filtre `ddagrab` (Desktop Duplication, FFmpeg 6 et plus). Si oui, l'écran est capturé par la carte graphique, comme OBS, au lieu de `gdigrab` qui passe par le processeur et n'arrive pas à tenir 1080p60 (images irrégulières → « Unstable » dans Twitch Inspector).
```rust
ddagrab=output_idx=0:framerate=60:draw_mouse=1,hwdownload,format=bgra
```

### [OUT-48] Métadonnées du flux
**Fichier** : `crates/lens-output/src/rtmp.rs`
Envoyées au serveur juste après l'acceptation de la publication (message `onMetaData`, comme OBS) : définition, images/s, codecs (7 = H.264, 10 = AAC), débits, et le nom du logiciel. Twitch Inspector l'affiche dans la colonne « Streaming Tool » : `Black-Lab LENS 0.7.0`, la version venant de `Cargo.toml`.
```rust
meta.encoder = (!software.is_empty()).then(|| software.to_owned());
```

### [OUT-49] `PreviewServer`
**Fichier** : `crates/lens-output/src/preview.rs`
Reçoit l'aperçu envoyé par FFmpeg : LENS ouvre un port TCP sur `127.0.0.1` (choisi par le système), FFmpeg s'y connecte et y écrit des images JPEG. Seule la dernière image est gardée.

### [OUT-50] Connexion de FFmpeg
**Fichier** : `crates/lens-output/src/preview.rs`
Une seule connexion acceptée, uniquement depuis la machine elle-même, dans les 20 s ; ensuite le port est refermé.

### [OUT-51] `JpegSplitter`
**Fichier** : `crates/lens-output/src/preview.rs`
Découpe le flux en images : une image JPEG commence par `FF D8` et finit par `FF D9` (FFmpeg n'écrit jamais `FF D9` au milieu d'une image). Une image de plus de 2 Mo est jetée.

### [OUT-52] Sortie d'aperçu FFmpeg
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Deuxième sortie du même FFmpeg : 10, 30 ou 60 images/s selon Paramètres › Diffusion › Aperçu (30 par défaut), netteté réglable (Paramètres › Diffusion › Aperçu (netteté)), sans le son. Elle montre l'image envoyée, sans capturer une deuxième fois, mais réduite et compressée en JPEG pour l'affichage : **la qualité du stream n'est pas celle de l'aperçu**.

### [OUT-66] `preview_quality`
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Trois niveaux : Économe (640 px, JPEG qualité 8), Standard (960 px, qualité 5, par défaut), Nette (1280 px, qualité 3 ; plus le chiffre est bas, meilleure est l'image). Plus net = plus de processeur pour l'aperçu seulement, le stream n'est pas touché.
```text
-map 0:v:0 -an -vf fps=10,scale=640:-2:flags=fast_bilinear -c:v mjpeg -q:v 8 -f mjpeg tcp://127.0.0.1:PORT
```


### [OUT-67] `list_video_devices`
**Fichier** : `crates/lens-output/src/capture.rs`
Liste des caméras. Windows : FFmpeg énumère les périphériques DirectShow (`-list_devices true -f dshow`) et `parse_dshow_devices` garde ceux marqués « video » (deux formats de sortie de FFmpeg gérés, testés). Linux : les nœuds `/dev/videoN`, avec le nom lu dans `/sys/class/video4linux`.
```rust
let video = tail.contains("(video)") || (in_video && !tail.contains("(audio)"));
```
### [OUT-53] Aperçu seul
**Fichier** : `crates/lens-output/src/pipeline.rs`
Lance FFmpeg avec la source vidéo et uniquement la sortie d'aperçu (pas de son, pas d'encodage H.264) : pour vérifier l'image avant de passer en direct.

### [OUT-54] `FrameSink`
**Fichier** : `crates/lens-output/src/pipeline.rs`
L'entrée d'images d'un FFmpeg en mode « Scène active ». Partagée entre le travail (qui la ferme à l'arrêt) et le compositeur (qui y écrit) : fermer l'entrée termine FFmpeg proprement.

### [OUT-55] Ouvrir l'entrée d'images
**Fichier** : `crates/lens-output/src/pipeline.rs`
En mode scène, l'entrée standard de FFmpeg sert aux images : on ne peut plus y écrire « q » pour l'arrêter, on la ferme.

### [OUT-56] `CaptureSpec`
**Fichier** : `crates/lens-output/src/capture.rs`
Ce qu'il faut capturer pour une source : écran (numéro), fenêtre (titre, Windows), webcam (périphérique), média (fichier local, en boucle ou non).

### [OUT-57] Arguments de capture
**Fichier** : `crates/lens-output/src/capture.rs`
Un petit FFmpeg par source, qui décode et redimensionne à la définition de sortie, puis écrit des images brutes : RVBA pour les captures d'écran et de fenêtre, YUV 4:2:0 pour les vidéos et webcams (`[RND-27]`). Les vidéos sont décodées par la carte graphique quand c'est possible (`-hwaccel auto`, sinon le processeur prend le relais) et gardent leur cadence d'origine : une vidéo à 30 i/s n'est plus doublée à 60 i/s, le Programme réutilise simplement la dernière image. Refusé : webcam Linux hors `/dev/video*`, média qui n'est pas un fichier local (pas d'URL réseau), fenêtre sous Linux (pas encore possible avec x11grab).


**Curseur (Windows, ddagrab)** : la carte graphique dessine le curseur avec un canal de transparence ; autour de la flèche, les pixels étaient marqués transparents et laissaient voir le calque du dessous (un carré sombre autour du curseur). `format=bgr0` jette ce canal : l'écran capturé est toujours opaque.
```text
hwdownload,format=bgra,format=bgr0,
```
### [OUT-58] `CaptureFeed`
**Fichier** : `crates/lens-output/src/capture.rs`
Lit les images de ce FFmpeg et garde la dernière. Supprimer la source arrête FFmpeg. Deux tampons tournent : plus aucune allocation ni copie de l'image entière à chaque image (avant : 8 Mo copiés 60 fois par seconde en 1080p).

### [OUT-65] `FrameFormat`
**Fichier** : `crates/lens-output/src/capture.rs`
Format des images d'une capture (`Rgba` ou `I420`) et taille d'une image. Les dimensions sont arrondies au pair en YUV 4:2:0.

### [OUT-59] `CaptureFeed::spawn`
**Fichier** : `crates/lens-output/src/capture.rs`
Même lecture que `start`, mais à partir d'une commande déjà préparée par l'appelant (programme et entrée standard au choix). Sert à la capture Wayland, où c'est GStreamer qui produit les images.
```rust
pub fn spawn(mut cmd: Command, width: u32, height: u32) -> Result<Self, OutputError>
```

### [OUT-60] `MixerAudio`
**Fichier** : `crates/lens-output/src/audio_feed.rs`
Source audio « mélangeur LENS » : une fabrique qui ouvre un robinet (`[AUD-53]`) par diffusion ou enregistrement. `lens-output` ne dépend pas de `lens-audio` : il reçoit juste une fonction qui lui donne des échantillons.

### [OUT-61] `select_channels`
**Fichier** : `crates/lens-output/src/audio_feed.rs`
Garde les canaux utiles des 8 du robinet : 0-1 pour le stream (B1), 2 à 7 pour l'enregistrement (trois pistes stéréo).

### [OUT-62] `pacing`
**Fichier** : `crates/lens-output/src/audio_feed.rs`
Si le mélangeur se tait (module déchargé, moteur redémarré), on envoie du silence pour que FFmpeg reste à l'heure et que la vidéo ne se bloque pas. S'il prend plus de 200 ms d'avance, le surplus est jeté.

### [OUT-63] `AudioFeed`
**Fichier** : `crates/lens-output/src/audio_feed.rs`
Petit serveur local (127.0.0.1, port libre) auquel FFmpeg se connecte pour lire le son en `f32le` 48 kHz. Il s'arrête avant FFmpeg à la fin : FFmpeg voit la fin du son et ferme proprement le fichier.

### [OUT-64] Pistes séparées à l'enregistrement
**Fichier** : `crates/lens-output/src/pipeline.rs` et `ffmpeg.rs`
L'enregistrement MKV contient trois pistes audio nommées : **Mix complet** (B2), **Micros seuls**, **Sans les micros**. Au montage, on peut remonter ou remplacer la voix là où une alerte la couvrait. Le stream, lui, n'a qu'une piste (B1).
```text
[1:a]asplit=3[s0][s1][s2];[s0]pan=stereo|c0=c0|c1=c1[a0];[s1]pan=stereo|c0=c2|c1=c3[a1];[s2]pan=stereo|c0=c4|c1=c5[a2]
```

### [OUT-45] `StreamTarget`
**Fichier** : `crates/lens-output/src/pipeline.rs`
Une destination : un nom affiché, une adresse RTMP(S) et sa clé.

### [OUT-46] `TargetSnapshot`
**Fichier** : `crates/lens-output/src/pipeline.rs`
État d'une destination à un instant : connectée, octets envoyés, temps bloqué, nombre de reconnexions, dernière erreur.

---

### [OUT-68] `ScreenGrab`
**Fichier** : `crates/lens-output/src/capture.rs`
Façon de capturer un écran sous Windows : GDI (ancien), Desktop Duplication (`ddagrab`), ou Desktop Duplication **seulement quand l'écran change** (`dup_frames=0`, FFmpeg 7 ou plus). Dans ce dernier cas le filtre `fps` est retiré et la sortie passe en `-fps_mode passthrough` : un écran immobile n'envoie plus aucune image, donc ni conversion, ni copie, ni envoi à la carte graphique.
```rust
let dup = if changes_only { ":dup_frames=0" } else { "" };
```

### [OUT-69] Entrée NV12 du moteur
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Quand la source vidéo est la scène, FFmpeg reçoit des images NV12 déjà converties par la carte (`[RND-39]`) : plus de `scale` ni de conversion de couleurs sur le processeur. Seul VA-API garde `format=nv12,hwupload`. La sortie est marquée BT.709 / plage TV pour que les lecteurs affichent les bonnes couleurs.

### [OUT-70] `filter_has_option`
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Lit l'aide d'un filtre (`ffmpeg -h filter=ddagrab`) pour savoir si une option existe. Sert à n'activer `dup_frames=0` que si le FFmpeg installé la connaît ; sinon la capture reste comme avant.

### [OUT-71] Replay en morceaux
**Fichier** : `crates/lens-output/src/ffmpeg.rs`
Le replay est un encodage de plus, écrit en morceaux MPEG-TS de 2 s dans un dossier temporaire. FFmpeg réécrit les plus anciens en boucle (`-segment_wrap`), en gardant la durée choisie plus 3 morceaux de marge. Une image clé est forcée toutes les 2 s pour que chaque morceau commence proprement. Le son est le mélange du stream (B1).
```rust
"-force_key_frames", "expr:gte(t,n_forced*2)",
"-f", "segment", "-segment_time", "2", "-segment_wrap", &wrap,
```

### [OUT-72] `OutputJob::start_replay`
**Fichier** : `crates/lens-output/src/pipeline.rs`
Lance le replay comme un enregistrement (`start_file`, commun avec `start_record`), vers les morceaux au lieu d'un fichier MKV.

### [OUT-73] `replay_parts`
**Fichier** : `crates/lens-output/src/replay.rs`
Choisit les morceaux les plus récents (par date de modification) qui couvrent la durée demandée, plus le morceau en cours d'écriture ; les morceaux vides sont ignorés.

### [OUT-74] `save_replay`
**Fichier** : `crates/lens-output/src/replay.rs`
Assemble ces morceaux sans réencoder (`-f concat … -c copy`) en un fichier MKV : la sauvegarde prend une fraction de seconde et ne coûte presque rien au processeur.

### [OUT-75] `PauseClock`
**Fichier** : `crates/lens-output/src/pause.rs`
Horloge de pause d'une sortie : un drapeau lu sans verrou à chaque image (`is_paused`) et le cumul du temps passé en pause.
```rust
pub struct PauseClock { paused: AtomicBool, state: Mutex<PauseState> }
```

### [OUT-76] `PauseClock::set`
**Fichier** : `crates/lens-output/src/pause.rs`
Met en pause ou reprend. Renvoie `false` si rien ne change (pause demandée alors qu'on est déjà en pause) : l'appelant n'envoie alors pas de notification en double.

### [OUT-77] `PauseClock::paused_for`
**Fichier** : `crates/lens-output/src/pause.rs`
Temps total passé en pause, pause en cours comprise. Sert à la durée affichée (« REC 00:01:12 » ne compte pas les pauses) et au rythme du son.

### [OUT-78] Son en pause
**Fichier** : `crates/lens-output/src/audio_feed.rs`
Pendant la pause, le son du mélangeur est lu puis jeté : rien n'est envoyé à FFmpeg. Le rythme est calculé sur le temps actif (temps écoulé moins `paused_for`), sinon LENS comblerait la pause avec du silence à la reprise.
```rust
let active = now.saturating_duration_since(started).saturating_sub(pause.paused_for(now));
```

### [OUT-79] Image en pause
**Fichier** : `crates/lens-output/src/pipeline.rs`
`FrameSink::write` n'envoie pas l'image pendant la pause mais répond « ouvert » : le moteur continue pour les autres sorties (le stream ne s'arrête pas). Comme FFmpeg date les images brutes à leur numéro, le fichier reprend sans trou ni image figée.

### [OUT-80] `can_pause`
**Fichier** : `crates/lens-output/src/pipeline.rs`
La pause n'est possible qu'avec l'image des scènes et le son du mélangeur : ce sont les deux entrées que LENS envoie lui-même à FFmpeg. Les autres (capture directe, bip, micro DirectShow) sont lues en temps réel par FFmpeg et se décaleraient.
```rust
settings.video == VideoSource::Scene && matches!(settings.audio, AudioSource::Mixer(_))
```

### [OUT-81] `OutputJob::set_paused`
**Fichier** : `crates/lens-output/src/pipeline.rs`
Pause d'un enregistrement. Refusée (avec la raison) si la sortie ne peut pas être mise en pause ; seul `start_record` rend une sortie pausable.

## lens-input (`INP`)

Règles de confidentialité de l'Input Display (validées) :
- rien n'est lu tant que le module n'est pas chargé **et** qu'une source Input Display n'est pas visible dans la scène active ;
- seul l'état appuyé / relâché d'une liste fixe de touches est gardé : pas d'historique, pas de texte reconstitué, rien sur le disque ni dans les journaux ;
- un badge « Écoute clavier · souris · manette » s'affiche dans la barre du haut tant que la lecture est active.

### [INP-01] `Key`
**Fichier** : `crates/lens-input/src/state.rs`
Toutes les touches que l'Input Display sait afficher : un clavier entier (rangée F, bloc principal, flèches et pavé de navigation, pavé numérique), 101 touches. Elles sont nommées d'après leur place sur un clavier américain (`Q`, `LeftBracket`…), comme le fait Windows ; la disposition AZERTY ou QWERTY ne change que le dessin et les étiquettes (`[INP-09]`). Toute autre touche est ignorée dès la lecture.
```rust
fn bit(self) -> u128 {
    1 << (self as u32)
}
```
Chaque touche est un bit d'un entier de 128 bits : l'état complet du clavier tient dans un seul nombre. La macro `keys!` écrit la liste une seule fois et en tire l'énumération, la liste `ALL` et l'identifiant texte (`id`) utilisé dans la configuration des couleurs.

### [INP-02] `MouseButton`
**Fichier** : `crates/lens-input/src/state.rs`
Les cinq boutons de la souris (gauche, milieu, droit, précédent, suivant), avec un identifiant (`MouseLeft`…) pour pouvoir les colorer comme des touches. La position du curseur n'est pas gardée.

### [INP-03] `PadButton` et `PadState`
**Fichier** : `crates/lens-input/src/state.rs`
Les 16 boutons d'une manette (les 4 boutons de face, gâchettes hautes et basses, Select/Start, clics des sticks, croix), chacun avec un identifiant (`PadSouth`…) pour pouvoir le colorer, et les valeurs des sticks et des gâchettes. Une gâchette basse compte comme « appuyée » au-delà de la moitié de sa course. `quantized` arrondit les valeurs au vingtième : l'image n'est redessinée que si la position change vraiment, pas à chaque micro-vibration du stick.

### [INP-04] `InputSnapshot`
**Fichier** : `crates/lens-input/src/state.rs`
L'état à un instant : touches, boutons de souris, manette. Seul cet état existe ; l'ancien est remplacé par le nouveau, sans liste ni historique.

### [INP-05] `Format` et `Layout`
**Fichier** : `crates/lens-input/src/layout.rs`
Format choisi dans les propriétés, repris de l'outil d'overlay de black-lab.fr : **A-RPG** (moitié gauche, par défaut), **MOBA** (compétences et raccourcis), **MMO** (barre de raccourcis étendue), **Clavier entier**, **Souris seule** ou **Manette**. Disposition : AZERTY (par défaut) ou QWERTY.

### [INP-06] `InputListener`
**Fichier** : `crates/lens-input/src/listener.rs`
Un fil qui lit l'état toutes les 15 ms et ne publie que s'il a changé (avec un numéro de version). Le moteur du Programme le crée quand une source Input Display devient visible et le supprime dès qu'elle ne l'est plus : la suppression arrête le fil. Sur un système pas encore pris en charge (Linux pour l'instant), `start` ne lance rien.

### [INP-07] Windows : clavier et souris
**Fichier** : `crates/lens-input/src/listener.rs`
Crate `device_query` : elle demande à Windows l'état actuel des touches (`GetAsyncKeyState`), sans « hook » qui verrait passer chaque frappe. `map_key` traduit chaque touche de la crate vers `[INP-01]`. Quelques touches ne sont pas lues par la crate (Impr. écran, Arrêt défil., Pause, Verr. num., Menu, la touche `<` et `!` de l'AZERTY, Entrée du pavé numérique) : elles sont dessinées en gris et ne s'allument pas.

### [INP-08] Windows : manettes
**Fichier** : `crates/lens-input/src/listener.rs`
Crate `gilrs` avec le moteur XInput : il lit la manette même quand LENS n'a pas le focus (indispensable pendant que tu joues). Manettes Xbox et compatibles XInput ; une manette PlayStation passe par Steam ou DS4Windows. Seule la première manette branchée est affichée.

### [INP-09] `Cap` (une touche dessinée)
**Fichier** : `crates/lens-input/src/layout.rs`
Une touche du dessin : la touche lue (ou aucune pour une touche décorative), son étiquette, sa place et sa taille en « unités » (une lettre = 1 × 1, comme les claviers réels : Tab 1,5 ; Verr. Maj 1,75 ; Maj 2,25…). Les tables `AZ_*` et `QW_*` donnent, rangée par rangée, quelle touche est à quelle place et ce qui est écrit dessus.
```rust
const AZ_TOP: Seq = &[k(Key::A, "A"), k(Key::Z, "Z"), k(Key::E, "E"), …, k(Key::RightBracket, "^"), k(Key::Semicolon, "$")];
```

### [INP-10] Format A-RPG
**Fichier** : `crates/lens-input/src/layout.rs`
Échap puis 5 chiffres, Tab puis 5 lettres, Verr. Maj puis 5 lettres, Maj puis 5 lettres, et Ctrl, Alt, Espace (aussi large que nécessaire). `compact` sait faire d'autres tailles si on veut un jour un autre format décalé.
```rust
Format::Arpg => compact(layout, [5, 5, 5, 5]),
```

### [INP-11] Clavier entier
**Fichier** : `crates/lens-input/src/layout.rs`
Clavier complet de 22,5 × 6,25 unités : rangée F, bloc principal (`[INP-14]`), pavé de navigation, flèches et pavé numérique. Un test vérifie que chaque rangée du bloc principal tombe pile à 15 unités, sur les deux dispositions.

### [INP-12] `caps` et `bounds`
**Fichier** : `crates/lens-input/src/layout.rs`
Liste des touches d'un format et taille totale en unités, pour que le dessin s'adapte à la taille de la source.

### [INP-13] `targets`
**Fichier** : `crates/lens-input/src/layout.rs`
Ce qu'on peut colorer pour un format : les touches du dessin (une seule fois chacune) et les boutons de la souris, ou les boutons de la manette avec leur nom selon le modèle (A, × ou B pour le même bouton du bas). C'est cette liste qui s'affiche en « ruban » dans les propriétés.

### [INP-14] `main_block` (bloc principal)
**Fichier** : `crates/lens-input/src/layout.rs`
Le bloc principal d'un clavier (15 × 5 unités) : ISO pour l'AZERTY (Entrée en deux morceaux, touche `<`), ANSI pour le QWERTY. Pour le format **MMO**, Échap prend la place de `²` et la touche Fn remplace la touche Windows de droite, comme dans l'outil d'origine ; pour le clavier entier, on garde `²` et Win.

### [INP-15] Format MOBA
**Fichier** : `crates/lens-input/src/layout.rs`
Grille droite (sans décalage entre les rangées), comme dans l'outil d'origine : 1 à 6, puis trois rangées de 4 lettres (A Z E R / Q S D F / W X C V en AZERTY, Q W E R / A S D F / Z X C V en QWERTY), puis Tab, Alt et Espace.

### [INP-16] `PadStyle` et `pad_label`
**Fichier** : `crates/lens-input/src/layout.rs`
Modèle de manette affiché : **Xbox** (A B X Y, LB/RB, LT/RT, LS/RS), **PlayStation** (× ○ □ △, L1/R1, L2/R2, SH/OP, L3/R3) ou **Switch** (B A Y X aux mêmes places physiques, L/R, ZL/ZR, − / +). Seuls les noms et les couleurs changent : le bouton du bas reste le même bouton pour Windows, quel que soit le dessin.

### [MDL-01] Trait `Module`
**Fichier** : `crates/lens-modules/src/lib.rs`
Le contrat que tout module doit remplir. Un *trait* Rust est une liste de fonctions qu'un type s'engage à fournir ; LENS ne manipule les modules qu'à travers lui. `Send` : le module peut passer d'un thread à un autre.
```rust
pub trait Module: Send {
    fn manifest(&self) -> &Manifest;
    fn load(&mut self, ctx: &ModuleContext) -> Result<(), ModuleError>;
    fn unload(&mut self) -> Result<(), ModuleError>;
    fn apply_settings(&mut self, settings: &serde_json::Value) -> Result<(), ModuleError>;
}
```

### [MDL-02] `Manifest`
**Fichier** : `crates/lens-modules/src/manifest.rs`
Carte d'identité d'un module : identifiant, nom, version (semver), catégorie, et capacités dont il a besoin.
```rust
pub struct Manifest {
    pub id: &'static str,
    pub name: &'static str,
    pub version: Version,
    pub category: Category,
    pub needs: &'static [Capability],
}
```

### [MDL-03] `Capability`
**Fichier** : `crates/lens-modules/src/manifest.rs`
Ce qu'un module peut demander à utiliser. Un module qui ne déclare pas une capacité ne l'obtient jamais.
```rust
pub enum Capability {
    PlatformChat, PlatformStats, PlatformEvents, PlatformBroadcastInfo,
    InputDevices, Gpu, AudioBus, Network,
}
```

### [MDL-04] `Category`
**Fichier** : `crates/lens-modules/src/manifest.rs`
Catégories du catalogue (filtres de l'écran Catalogue).
```rust
pub enum Category {
    Drawing, VideoEffects, Audio, Automation, NetworkOutput, Display, Platforms, Aura,
}
```

### [MDL-05] `ModuleError`
**Fichier** : `crates/lens-modules/src/error.rs`
Toutes les erreurs possibles autour des modules. `RolledBack` signale une mise à jour annulée : l'ancienne version a été restaurée, et l'erreur d'origine est conservée à l'intérieur.
```rust
pub enum ModuleError {
    Unknown(String),
    Duplicate(String),
    CapabilityDenied { module: String, capability: Capability },
    LoadFailed { module: String, reason: String },
    UnloadFailed { module: String, reason: String },
    InvalidSettings { module: String, reason: String },
    NotNewer { current: Version, new: Version },
    RolledBack(Box<ModuleError>),
}
```

### [MDL-06] `ModuleContext`
**Fichier** : `crates/lens-modules/src/context.rs`
Boîte à outils donnée au module à son chargement. Pour l'instant : la liste des capacités accordées. Accueillera ensuite l'accès au bus d'événements, aux sources et aux services de `lens-platforms`.
```rust
pub struct ModuleContext {
    module: String,
    granted: BTreeSet<Capability>,
}
```

### [MDL-07] Vérification d'une capacité
**Fichier** : `crates/lens-modules/src/context.rs`
Le module appelle `require` avant d'utiliser un service ; refus si la capacité n'a pas été accordée.
```rust
pub fn require(&self, capability: Capability) -> Result<(), ModuleError> {
    if self.has(capability) { Ok(()) } else { Err(ModuleError::CapabilityDenied { .. }) }
}
```

### [MDL-08] `ModuleState`
**Fichier** : `crates/lens-modules/src/registry.rs`
État de la « case » : chargé ou déchargé.
```rust
pub enum ModuleState { Unloaded, Loaded }
```

### [MDL-09] `Registry`
**Fichier** : `crates/lens-modules/src/registry.rs`
Le catalogue en mémoire : tous les modules connus, leur état, leurs réglages, et les capacités que l'utilisateur autorise.
```rust
pub struct Registry {
    entries: BTreeMap<String, Entry>,
    allowed: BTreeSet<Capability>,
}
```

### [MDL-10] Enregistrement d'un module
**Fichier** : `crates/lens-modules/src/registry.rs`
Ajoute un module au catalogue, **déchargé**. Refuse un identifiant déjà présent.
```rust
pub fn register(&mut self, module: Box<dyn Module>, settings: serde_json::Value) -> Result<(), ModuleError>
```

### [MDL-11] Chargement
**Fichier** : `crates/lens-modules/src/registry.rs`
Charge un module s'il ne l'est pas déjà.
```rust
pub fn load(&mut self, id: &str) -> Result<(), ModuleError>
```

### [MDL-12] Déchargement
**Fichier** : `crates/lens-modules/src/registry.rs`
Décharge un module s'il est chargé.
```rust
pub fn unload(&mut self, id: &str) -> Result<(), ModuleError>
```

### [MDL-13] La « case » Charger/Décharger
**Fichier** : `crates/lens-modules/src/registry.rs`
Fonction appelée directement par l'interrupteur du catalogue.
```rust
pub fn set_loaded(&mut self, id: &str, loaded: bool) -> Result<(), ModuleError> {
    if loaded { self.load(id) } else { self.unload(id) }
}
```

### [MDL-14] Mise à jour des réglages
**Fichier** : `crates/lens-modules/src/registry.rs`
Applique les nouveaux réglages si le module tourne, puis les mémorise. Un module déchargé les recevra à son prochain chargement.
```rust
pub fn update_settings(&mut self, id: &str, settings: serde_json::Value) -> Result<(), ModuleError>
```

### [MDL-15] Mise à jour d'un module avec retour arrière
**Fichier** : `crates/lens-modules/src/registry.rs`
Refuse une version qui n'est pas plus récente. Décharge l'ancienne version, installe la nouvelle et la recharge avec les mêmes réglages. Si le chargement échoue, l'ancienne version est remise en place et rechargée, puis l'erreur est renvoyée enveloppée dans `RolledBack`.
```rust
match activate(entry, allowed) {
    Ok(()) => Ok(()),
    Err(err) => {
        entry.module = previous;
        activate(entry, allowed)?;
        Err(ModuleError::RolledBack(Box::new(err)))
    }
}
```

### [MDL-16] Activation d'un module
**Fichier** : `crates/lens-modules/src/registry.rs`
Vérifie que toutes les capacités demandées sont autorisées, construit le contexte avec **seulement** ces capacités, charge le module et lui applique ses réglages. Si les réglages échouent, le module est déchargé aussitôt.
```rust
if let Some(denied) = needs.iter().find(|c| !allowed.contains(c)) {
    return Err(ModuleError::CapabilityDenied { .. });
}
let ctx = ModuleContext::new(id, needs.iter().copied());
entry.module.load(&ctx)?;
```

---

## lens-platforms (`PLT`)

### [PLT-01] `Platform`
**Fichier** : `crates/lens-platforms/src/lib.rs`
Plateformes de diffusion prises en charge.
```rust
pub enum Platform { Twitch, YouTube, Kick }
```

### [PLT-02] `Secret`
**Fichier** : `crates/lens-platforms/src/lib.rs`
Enveloppe pour un jeton ou une clé de stream. Son affichage de débogage (`Debug`) est masqué : un secret ne peut pas fuiter dans un journal par accident. Pour lire la valeur, il faut appeler `expose()`, ce qui rend chaque usage visible dans le code.
```rust
impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}
```

### [PLT-03] `CredentialError`
**Fichier** : `crates/lens-platforms/src/lib.rs`
Erreurs d'accès au trousseau.
```rust
pub enum CredentialError { Unavailable(String), Denied }
```

### [PLT-04] Trait `CredentialStore`
**Fichier** : `crates/lens-platforms/src/lib.rs`
Contrat du coffre à secrets. L'implémentation réelle utilisera le trousseau du système (Secret Service sous Linux, Gestionnaire d'identification sous Windows).
```rust
pub trait CredentialStore: Send + Sync {
    fn get(&self, platform: Platform) -> Result<Option<Secret>, CredentialError>;
    fn set(&mut self, platform: Platform, secret: Secret) -> Result<(), CredentialError>;
    fn delete(&mut self, platform: Platform) -> Result<(), CredentialError>;
}
```

### [PLT-05] `MemoryStore`
**Fichier** : `crates/lens-platforms/src/lib.rs`
Coffre en mémoire, pour les tests et le développement. Rien n'est écrit sur le disque.
```rust
pub struct MemoryStore {
    secrets: BTreeMap<Platform, Secret>,
}
```

### [PLT-06] `TokenSet`
**Fichier** : `crates/lens-platforms/src/tokens.rs`
Jeton d'accès, jeton de rafraîchissement, date d'expiration (secondes Unix) et autorisations accordées. Les deux jetons sont des `Secret` : rien ne fuit dans les journaux.
```rust
pub struct TokenSet {
    pub access: Secret,
    pub refresh: Option<Secret>,
    pub expires_at: u64,
    pub scopes: Vec<String>,
}
```

### [PLT-07] Passage par le trousseau
**Fichier** : `crates/lens-platforms/src/tokens.rs`
Transforme le `TokenSet` en un seul `Secret` (JSON) pour le trousseau, et inversement.
```rust
pub fn to_secret(&self) -> Result<Secret, serde_json::Error>
pub fn from_secret(secret: &Secret) -> Result<Self, serde_json::Error>
```

### [PLT-08] Expiration avec marge
**Fichier** : `crates/lens-platforms/src/tokens.rs`
Vrai si le jeton expire dans moins de `margin_secs`. LENS rafraîchit 5 minutes avant l'échéance.
```rust
pub fn expires_within(&self, now: u64, margin_secs: u64) -> bool {
    now.saturating_add(margin_secs) >= self.expires_at
}
```

### [PLT-09] `KeyringStore`
**Fichier** : `crates/lens-platforms/src/keyring_store.rs`
Le vrai coffre : trousseau du système via la crate `keyring` (Secret Service sous Linux, Gestionnaire d'identification sous Windows). Service `fr.black-lab.lens`, une entrée par plateforme. Une entrée absente n'est pas une erreur.
```rust
match Self::entry(platform)?.get_password() {
    Ok(value) => Ok(Some(Secret::new(value))),
    Err(keyring::Error::NoEntry) => Ok(None),
    Err(err) => Err(map_error(err)),
}
```

### [PLT-10] Erreurs du trousseau
**Fichier** : `crates/lens-platforms/src/keyring_store.rs`
Traduit les erreurs de `keyring` en `CredentialError`.
```rust
fn map_error(err: keyring::Error) -> CredentialError
```

### [PLT-11] `PlatformEvent`
**Fichier** : `crates/lens-platforms/src/events.rs`
Tout ce qu'une plateforme peut signaler à LENS : message de chat, follow, abonnement, raid, début/fin de stream, statistiques, état de connexion. Sérialisé avec un champ `kind` pour l'interface. Tous les textes sont des `ExternalText`.
```rust
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlatformEvent {
    Chat { platform: Platform, user: ExternalText, text: ExternalText, color: Option<String> },
    Follow { .. }, Subscribe { .. }, Raid { .. }, Live { .. }, Stats { .. }, Status { .. },
}
```

### [PLT-12] `ConnectionStatus`
**Fichier** : `crates/lens-platforms/src/events.rs`
État d'une connexion : déconnecté, en cours, connecté (avec le pseudo), erreur (avec le message).
```rust
pub enum ConnectionStatus { Disconnected, Connecting, Connected { login: ExternalText }, Error { message: String } }
```

### [PLT-13] Couleur de pseudo
**Fichier** : `crates/lens-platforms/src/events.rs`
Seul un code `#RRGGBB` est accepté. Une couleur piégée (`red;background:url(…)`) est jetée.
```rust
pub fn sanitize_color(raw: &str) -> Option<String>
```

### [PLT-14] Adresses Twitch
**Fichier** : `crates/lens-platforms/src/twitch/mod.rs`
Les trois seules adresses que LENS contacte pour Twitch.
```rust
pub const AUTH_BASE: &str = "https://id.twitch.tv/oauth2";
pub const HELIX_BASE: &str = "https://api.twitch.tv/helix";
pub const EVENTSUB_URL: &str = "wss://eventsub.wss.twitch.tv/ws";
```

### [PLT-15] Autorisations demandées
**Fichier** : `crates/lens-platforms/src/twitch/mod.rs`
Le minimum pour le chat, les followers, les abonnements et la modification du titre. Détail dans `docs/TWITCH.md`.
```rust
pub const SCOPES: &[&str] = &["user:read:chat", "user:write:chat", "moderator:read:followers", "channel:read:subscriptions", "channel:manage:broadcast", "channel:read:stream_key"];
```

### [PLT-16] `TwitchError`
**Fichier** : `crates/lens-platforms/src/twitch/mod.rs`
Erreurs Twitch avec des messages en français prêts à afficher. Les erreurs réseau ne contiennent jamais l'adresse complète (qui pourrait porter un jeton).
```rust
pub enum TwitchError { Http(String), Api { status: u16, message: String }, Parse(String), Expired, Denied, Unauthorized, UntrustedUrl(String), Credential(CredentialError) }
```

### [PLT-17] `DeviceAuthorization`
**Fichier** : `crates/lens-platforms/src/twitch/oauth.rs`
Réponse de Twitch au début de la connexion : le code à afficher (`user_code`), l'adresse d'activation, la durée de validité et l'intervalle d'interrogation. Le `device_code` est un `Secret` exclu du JSON envoyé à l'interface (`#[serde(skip)]`).
```rust
pub struct DeviceAuthorization {
    #[serde(skip)]
    pub device_code: Secret,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}
```

### [PLT-18] `PollOutcome`
**Fichier** : `crates/lens-platforms/src/twitch/oauth.rs`
Résultat d'une interrogation : toujours en attente, ralentir, ou connexion accordée.
```rust
pub enum PollOutcome { Pending, SlowDown, Granted(TokenSet) }
```

### [PLT-19] `Identity`
**Fichier** : `crates/lens-platforms/src/twitch/oauth.rs`
Qui est connecté : pseudo, identifiant numérique, durée restante du jeton.
```rust
pub struct Identity { pub login: String, pub user_id: String, pub expires_in: u64 }
```

### [PLT-20] Adresse d'activation de confiance
**Fichier** : `crates/lens-platforms/src/twitch/oauth.rs`
LENS n'ouvre dans le navigateur qu'une adresse `twitch.tv/activate` ou `id.twitch.tv`. Une réponse piégée ne peut pas rediriger l'utilisateur ailleurs.
```rust
pub fn is_trusted_verification_uri(uri: &str) -> bool {
    uri.starts_with("https://www.twitch.tv/activate") || uri.starts_with("https://id.twitch.tv/")
}
```

### [PLT-21] Lecture du code d'activation
**Fichier** : `crates/lens-platforms/src/twitch/oauth.rs`
Vérifie l'adresse d'activation et le format du code (lettres, chiffres, tiret, 32 caractères max) avant de l'afficher. L'intervalle est borné entre 1 et 60 secondes.
```rust
pub fn parse_device_response(status: u16, body: &str) -> Result<DeviceAuthorization, TwitchError>
```

### [PLT-22] Lecture de la réponse « jeton »
**Fichier** : `crates/lens-platforms/src/twitch/oauth.rs`
Fonction pure (testée sans réseau) : 200 → jetons ; `authorization_pending` → attendre ; `slow_down` → ralentir ; `expired_token` → code expiré ; `access_denied` → refusé.
```rust
match message.as_str() {
    "authorization_pending" => Ok(PollOutcome::Pending),
    "slow_down" => Ok(PollOutcome::SlowDown),
    "expired_token" | "invalid device code" => Err(TwitchError::Expired),
    "access_denied" => Err(TwitchError::Denied),
```

### [PLT-23] Lecture de la validation
**Fichier** : `crates/lens-platforms/src/twitch/oauth.rs`
200 → identité ; 401 → jeton plus valable.
```rust
pub fn parse_validate_response(status: u16, body: &str) -> Result<Identity, TwitchError>
```

### [PLT-24] Demande de code d'activation
**Fichier** : `crates/lens-platforms/src/twitch/oauth.rs`
`POST /oauth2/device` avec le Client ID et les autorisations. Aucun secret.
```rust
pub async fn request_device_code(http: &reqwest::Client, client_id: &str) -> Result<DeviceAuthorization, TwitchError>
```

### [PLT-25] Interrogation
**Fichier** : `crates/lens-platforms/src/twitch/oauth.rs`
`POST /oauth2/token` avec `grant_type=urn:ietf:params:oauth:grant-type:device_code`, répété tant que l'utilisateur n'a pas validé.
```rust
pub async fn poll_token(http: &reqwest::Client, client_id: &str, device: &DeviceAuthorization, now: u64) -> Result<PollOutcome, TwitchError>
```

### [PLT-26] Rafraîchissement
**Fichier** : `crates/lens-platforms/src/twitch/oauth.rs`
Obtient un nouveau jeton avec le jeton de rafraîchissement, sans secret (client public). Un refus signifie qu'il faut reconnecter le compte.
```rust
pub async fn refresh(http: &reqwest::Client, client_id: &str, tokens: &TokenSet, now: u64) -> Result<TokenSet, TwitchError>
```

### [PLT-27] Validation
**Fichier** : `crates/lens-platforms/src/twitch/oauth.rs`
`GET /oauth2/validate` : vérifie le jeton et récupère l'identité.
```rust
pub async fn validate(http: &reqwest::Client, tokens: &TokenSet) -> Result<Identity, TwitchError>
```

### [PLT-28] Révocation
**Fichier** : `crates/lens-platforms/src/twitch/oauth.rs`
`POST /oauth2/revoke` à la déconnexion : le jeton devient inutilisable chez Twitch, même s'il avait été copié.
```rust
pub async fn revoke(http: &reqwest::Client, client_id: &str, tokens: &TokenSet) -> Result<(), TwitchError>
```

### [PLT-29] `StreamInfo`
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
Stream en cours : nombre de viewers et heure de début.
```rust
pub struct StreamInfo { pub viewers: u64, pub started_at: String }
```

### [PLT-30] Client Helix
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
Emprunte le client HTTP, le Client ID et le jeton le temps d'une requête (`'a` : rien n'est copié ni conservé).
```rust
pub struct Helix<'a> {
    pub http: &'a reqwest::Client,
    pub client_id: &'a str,
    pub access: &'a Secret,
}
```

### [PLT-31] Nombre de followers
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
`GET /channels/followers?broadcaster_id=…&first=1` : seul le champ `total` est lu.
```rust
pub async fn followers_total(&self, broadcaster_id: &str) -> Result<u64, TwitchError>
```

### [PLT-32] Stream en cours
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
`GET /streams?user_id=…` : `None` si la chaîne est hors ligne.
```rust
pub async fn stream(&self, user_id: &str) -> Result<Option<StreamInfo>, TwitchError>
```

### [PLT-33] Abonnement EventSub
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
`POST /eventsub/subscriptions` avec le transport WebSocket et l'identifiant de session. Twitch répond 202 si c'est accepté.
```rust
pub async fn subscribe(&self, session_id: &str, kind: &str, version: &str, condition: Value) -> Result<(), TwitchError>
```

### [PLT-34] Lecture du total de followers
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
Fonction pure, testée.
```rust
pub fn parse_followers_total(body: &Value) -> u64
```

### [PLT-35] Lecture du stream
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
Fonction pure : ne garde que `type = live`, coupe `started_at` à 40 caractères.
```rust
pub fn parse_stream(body: &Value) -> Option<StreamInfo>
```

### [PLT-36] `WsMessage`
**Fichier** : `crates/lens-platforms/src/twitch/eventsub.rs`
Les types de messages du WebSocket EventSub : bienvenue (identifiant de session), keepalive, notification, demande de reconnexion, révocation.
```rust
pub enum WsMessage { Welcome { session_id: String, keepalive_secs: u64 }, Keepalive, Notification(Option<PlatformEvent>), Reconnect { url: String }, Revocation { kind: String }, Unknown }
```

### [PLT-37] Reconnexion de confiance
**Fichier** : `crates/lens-platforms/src/twitch/eventsub.rs`
Twitch peut demander de se reconnecter ailleurs. LENS n'accepte qu'une adresse `wss://eventsub.wss.twitch.tv/`.
```rust
pub fn is_trusted_reconnect_url(url: &str) -> bool {
    url.starts_with("wss://eventsub.wss.twitch.tv/")
}
```

### [PLT-38] Lecture d'un message WebSocket
**Fichier** : `crates/lens-platforms/src/twitch/eventsub.rs`
Fonction pure : lit `metadata.message_type` et construit le `WsMessage`.
```rust
pub fn parse_ws_message(raw: &str) -> Result<WsMessage, TwitchError>
```

### [PLT-39] Notification → événement LENS
**Fichier** : `crates/lens-platforms/src/twitch/eventsub.rs`
Traduit `channel.chat.message`, `channel.follow`, `channel.subscribe`, `channel.raid`, `stream.online` et `stream.offline` en `PlatformEvent`. Chaque texte passe par `ExternalText`, chaque couleur par `sanitize_color`.
```rust
"channel.chat.message" => Some(PlatformEvent::Chat {
    platform,
    user: ExternalText::username(s("chatter_user_name")),
    text: ExternalText::message(..),
    color: sanitize_color(s("color")),
}),
```

### [PLT-40] `TwitchSession`
**Fichier** : `crates/lens-platforms/src/twitch/session.rs`
Une connexion Twitch active, qui tourne en tâche de fond. La supprimer (`Drop`) l'arrête aussitôt, tâches filles comprises (`AbortOnDrop`).
```rust
impl Drop for TwitchSession {
    fn drop(&mut self) {
        self.handle.abort();
    }
}
```

### [PLT-41] Rafraîchir et mémoriser
**Fichier** : `crates/lens-platforms/src/twitch/session.rs`
Rafraîchit le jeton, l'enregistre dans le trousseau, puis le remplace en mémoire.
```rust
async fn refresh_tokens(&self) -> Result<(), TwitchError>
```

### [PLT-42] Identité au démarrage
**Fichier** : `crates/lens-platforms/src/twitch/session.rs`
Rafraîchit si le jeton expire bientôt, valide, et retente une fois après rafraîchissement si Twitch répond 401.
```rust
async fn identity(&self) -> Result<Identity, TwitchError>
```

### [PLT-43] Déroulé d'une session
**Fichier** : `crates/lens-platforms/src/twitch/session.rs`
Connexion → identité → statistiques en parallèle → boucle EventSub. Chaque étape est signalée à l'interface par un événement `Status`.
```rust
async fn run(ctx: Arc<Ctx>)
```

### [PLT-44] Boucle des statistiques
**Fichier** : `crates/lens-platforms/src/twitch/session.rs`
Toutes les 30 secondes : followers et stream. Un 401 déclenche un rafraîchissement ; une coupure réseau est simplement retentée au tour suivant.
```rust
async fn stats_loop(ctx: Arc<Ctx>, user_id: String)
```

### [PLT-45] Boucle EventSub
**Fichier** : `crates/lens-platforms/src/twitch/session.rs`
Se reconnecte sans fin, avec une attente progressive de 5, 5, 10, 10 puis 30 secondes (comme ta Status Bar). Ne s'arrête que si le compte doit être reconnecté.
```rust
const BACKOFF_SECS: [u64; 5] = [5, 5, 10, 10, 30];
```

### [PLT-46] Abonnements EventSub
**Fichier** : `crates/lens-platforms/src/twitch/session.rs`
Les six événements suivis pour la chaîne connectée.
```rust
("channel.chat.message", "1", json!({ "broadcaster_user_id": user_id, "user_id": user_id })),
("channel.follow", "2", json!({ "broadcaster_user_id": user_id, "moderator_user_id": user_id })),
```

### [PLT-47] Une connexion WebSocket
**Fichier** : `crates/lens-platforms/src/twitch/session.rs`
Connexion, attente du message de bienvenue (15 s max), abonnements, puis lecture. Si Twitch se tait plus longtemps que `keepalive + 10` secondes, la connexion est considérée morte et relancée.
```rust
let silence = Duration::from_secs(keepalive_secs.saturating_add(10));
```

### [PLT-48] Clé de stream via l'API
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
`GET /helix/streams/key?broadcaster_id=…` (autorisation `channel:read:stream_key`). La clé revient dans un `Secret`.
```rust
pub async fn stream_key(&self, broadcaster_id: &str) -> Result<Secret, TwitchError>
```

### [PLT-49] Lecture de la clé
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
Fonction pure : la clé doit être non vide, 256 caractères max, ASCII visible.
```rust
pub fn parse_stream_key(body: &Value) -> Option<Secret>
```

### [PLT-50] Récupérer la clé depuis le compte
**Fichier** : `crates/lens-platforms/src/twitch/account.rs`
Rafraîchit le jeton si besoin, valide, vérifie que l'autorisation `channel:read:stream_key` a été accordée (sinon : « reconnecte ton compte »), puis demande la clé. Renvoie aussi les jetons rafraîchis pour qu'ils soient enregistrés.
```rust
pub async fn fetch_stream_key(http: &reqwest::Client, client_id: &str, tokens: TokenSet) -> Result<(Secret, Option<TokenSet>), TwitchError>
```

### [PLT-51] `ChannelInfo`
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
Titre, identifiant et nom de catégorie, langue de la chaîne. Tout passe par `ExternalText` (caractères de contrôle et d'inversion retirés, longueur limitée).

### [PLT-52] `Category`
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
Une catégorie Twitch (jeu ou « Just Chatting ») : identifiant numérique et nom.

### [PLT-53] Envoyer un message de chat
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
`POST /chat/messages`. Twitch peut répondre 200 tout en refusant le message (mode abonnés, doublon, AutoMod) : on lit `is_sent` et on remonte la raison.

### [PLT-54] Lire les infos de la chaîne
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
`GET /channels?broadcaster_id=…`.

### [PLT-55] Modifier les infos de la chaîne
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
`PATCH /channels` avec titre, catégorie (`game_id`) et langue. Twitch répond 204 sans contenu.

### [PLT-56] Rechercher une catégorie
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
`GET /search/categories`, 10 résultats maximum.

### [PLT-57] Message refusé
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
`None` si le message est parti, sinon la raison donnée par Twitch (nettoyée).

### [PLT-58] Lecture des infos de chaîne
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
Transforme la réponse JSON en `ChannelInfo`. Le titre peut contenir `<b>` : il reste du texte, l'interface l'affiche tel quel (règle 4).

### [PLT-59] Lecture des catégories
**Fichier** : `crates/lens-platforms/src/twitch/helix.rs`
Ne garde que les catégories dont l'identifiant est purement numérique : rien d'autre ne peut être renvoyé à Twitch ensuite.

### [PLT-60] `Authorized`
**Fichier** : `crates/lens-platforms/src/twitch/account.rs`
Jetons valides + identité du compte + « ont-ils été rafraîchis ? ». Sert de point de départ à toutes les actions faites au nom de l'utilisateur.

### [PLT-61] Préparer un appel au nom du compte
**Fichier** : `crates/lens-platforms/src/twitch/account.rs`
Factorise ce que faisait `[PLT-50]` : rafraîchit si le jeton expire dans moins de 5 min, valide (et rafraîchit une fois si Twitch répond 401), puis vérifie que l'autorisation nécessaire a été accordée.
```rust
pub async fn authorize(http: &reqwest::Client, client_id: &str, tokens: TokenSet, scope: &'static str) -> Result<Authorized, TwitchError>
```

### [PLT-62] Répondre dans le chat
**Fichier** : `crates/lens-platforms/src/twitch/account.rs`
Autorisation `user:write:chat`. L'expéditeur et la chaîne sont le compte connecté : LENS écrit dans ton propre chat.

### [PLT-63] Infos de la chaîne du compte
**Fichier** : `crates/lens-platforms/src/twitch/account.rs`
Autorisation `channel:manage:broadcast`.

### [PLT-64] Mise à jour des infos
**Fichier** : `crates/lens-platforms/src/twitch/account.rs`
Même autorisation ; titre, catégorie et langue sont vérifiés avant par `[APP-106]`.

### [PLT-65] Recherche de catégories
**Fichier** : `crates/lens-platforms/src/twitch/account.rs`
Même autorisation que la mise à jour : la recherche ne sert qu'à la remplir.

### [PLT-66] Réabonnements, abonnements offerts, bits
**Fichier** : `crates/lens-platforms/src/twitch/eventsub.rs`
Trois évènements de plus pour la Gamebar et le chat : réabonnement (avec le nombre de mois), abonnements offerts (avec le total ; les abonnements reçus en cadeau ne sont plus annoncés un par un) et bits. Un don anonyme s'affiche « Anonyme ». Les bits demandent l'autorisation `bits:read` : un compte connecté avant doit être reconnecté pour les voir, le reste marche sans.

---

## lens-aura (`AUR`)

Serveur compatible **obs-websocket 5** : ce que BLAST Broadcaster, Streamer.bot, Touch Portal ou un Stream Deck savent déjà dire à OBS, ils peuvent le dire à LENS. Voir aussi `docs/AURA.md`.

### [AUR-01] `intent`
**Fichier** : `crates/lens-aura/src/protocol.rs`
Familles d'événements du protocole (scènes, entrées, sorties…), une par bit. Un client choisit à l'identification celles qu'il veut recevoir ; sans choix, il reçoit tout sauf les événements très fréquents.

### [AUR-02] `close`
**Fichier** : `crates/lens-aura/src/protocol.rs`
Codes de fermeture de la connexion définis par obs-websocket (mauvais mot de passe 4009, message illisible 4002, pas encore identifié 4007…).

### [AUR-03] `Status`
**Fichier** : `crates/lens-aura/src/protocol.rs`
Codes de réponse à une requête : 100 réussite, 204 requête inconnue, 300 champ manquant, 500/501 sortie déjà lancée / pas lancée, 600 introuvable, 604 état incompatible, 702 échec.

### [AUR-04] `base64`
**Fichier** : `crates/lens-aura/src/protocol.rs`
Encodage Base64 (RFC 4648) pour le défi d'authentification et les captures renvoyées en texte.

### [AUR-05] `auth_response`
**Fichier** : `crates/lens-aura/src/protocol.rs`
Calcul imposé par obs-websocket : `base64(sha256(base64(sha256(mot_de_passe + sel)) + défi))`. Le serveur tire un sel et un défi aléatoires (32 octets) à chaque connexion, calcule la réponse attendue et la compare en temps constant (`same`) pour ne rien laisser deviner par la durée de la comparaison.
```rust
let secret = base64(&Sha256::digest(format!("{password}{salt}").as_bytes()));
base64(&Sha256::digest(format!("{secret}{challenge}").as_bytes()))
```

### [AUR-06] `parse`
**Fichier** : `crates/lens-aura/src/protocol.rs`
Lit un message reçu : identification (op 1), ré-identification (op 3), requête (op 6) ou lot de requêtes (op 8, 64 au plus). Un message mal formé donne directement le code de fermeture à renvoyer.

### [AUR-07] Messages envoyés
**Fichier** : `crates/lens-aura/src/protocol.rs`
`hello` (op 0, avec le défi s'il y a un mot de passe), `identified` (op 2), `response` (op 7), `batch_response` (op 9), `event` (op 5).

### [AUR-08] `Host`
**Fichier** : `crates/lens-aura/src/server.rs`
Ce que le serveur demande à l'application : traiter une requête (`request`), donner la liste des requêtes connues, et être prévenue quand le nombre de clients change. La crate ne connaît rien de LENS : `lens-app` fournit l'hôte (`[APP-233]`).

### [AUR-09] `AuraServer`
**Fichier** : `crates/lens-aura/src/server.rs`
Écoute TCP (8 clients au plus, messages de 1 Mo au plus), diffusion des événements à tous les clients identifiés, arrêt propre : `shutdown` attend que le port soit vraiment libéré avant de rendre la main, pour pouvoir redémarrer aussitôt sur le même port.

### [AUR-10] Session d'un client
**Fichier** : `crates/lens-aura/src/server.rs`
Poignée de main WebSocket (10 s au plus), `Hello`, identification (10 s au plus) avec vérification du mot de passe, puis boucle : requêtes du client d'un côté, événements de LENS de l'autre. Un mauvais mot de passe est refusé après 1 s d'attente, ce qui rend l'essai de mots de passe à la chaîne très lent.

### [AUR-11] Exécution d'une requête
**Fichier** : `crates/lens-aura/src/server.rs`
`GetVersion` est servi par la crate elle-même. Les autres partent vers l'hôte dans un fil à part (`spawn_blocking`) : une requête lente (lancer un stream) ne bloque ni les autres clients ni les événements.

### [AUR-12] `Vault`
**Fichier** : `crates/lens-aura/src/vault.rs`
Mot de passe Aura dans le trousseau du système (`fr.black-lab.lens` / `aura-password`), jamais dans la configuration ni les journaux.

### [AUR-13] `random_password`
**Fichier** : `crates/lens-aura/src/vault.rs`
Mot de passe de 20 à 24 lettres et chiffres tirés au hasard par le système, pour le bouton « Générer ».

## lens-app (`APP`)

### [APP-01] Point d'entrée Tauri
**Fichier** : `crates/lens-app/src/main.rs`
Démarre l'application. Au lancement (`setup`), on calcule le chemin de la configuration dans le dossier de config du système (`~/.config/fr.black-lab.lens/config.json` sous Linux, `%APPDATA%\fr.black-lab.lens\config.json` sous Windows), on crée l'état de l'app et on le confie à Tauri (`manage`), protégé par un `Mutex` pour qu'une seule commande le modifie à la fois. `generate_handler!` liste les seules commandes que l'interface a le droit d'appeler.
```rust
tauri::Builder::default()
    .setup(|app| {
        let config_path = app.path().app_config_dir()?.join("config.json");
        app.manage(Mutex::new(AppState::init(Some(config_path))));
        Ok(())
    })
    .invoke_handler(tauri::generate_handler![
        commands::get_state,
        commands::set_module_loaded,
        commands::set_glass
    ])
```
La ligne `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` en tête de fichier empêche l'ouverture d'une console noire sous Windows en version finale.

### [APP-02] `CatalogEntry`
**Fichier** : `crates/lens-app/src/catalog.rs`
Fiche d'un module intégré telle qu'affichée dans le catalogue : identifiant, nom, catégorie, auteur, description, capacités demandées, et chargé ou non au tout premier lancement.
```rust
pub struct CatalogEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub category: Category,
    pub author: &'static str,
    pub description: &'static str,
    pub needs: &'static [Capability],
    pub default_loaded: bool,
}
```

### [APP-03] `BuiltinModule`
**Fichier** : `crates/lens-app/src/catalog.rs`
Module intégré provisoire : il respecte le contrat `Module` (il vérifie ses capacités au chargement) mais ne fait encore rien. Chaque module sera remplacé par sa vraie implémentation, crate par crate.
```rust
fn load(&mut self, ctx: &ModuleContext) -> Result<(), ModuleError> {
    for capability in self.manifest.needs {
        ctx.require(*capability)?;
    }
    self.running = true;
    Ok(())
}
```

### [APP-04] Libellés des catégories
**Fichier** : `crates/lens-app/src/catalog.rs`
Traduit chaque `Category` en libellé français pour les filtres du catalogue.
```rust
pub fn category_label(category: Category) -> &'static str {
    match category {
        Category::Drawing => "Dessin et annotations",
```

### [APP-05] `CATALOG`
**Fichier** : `crates/lens-app/src/catalog.rs`
Liste des 25 modules intégrés. Les 11 premiers sont chargés au premier lancement, les autres déchargés. Les alias `C` et `K` raccourcissent `Capability` et `Category` pour garder une ligne par module.
```rust
pub const CATALOG: &[CatalogEntry] = &[
    CatalogEntry { id: "surface-dessin", name: "Surface de dessin", category: K::Drawing, .. },
```

### [APP-06] `AppState`
**Fichier** : `crates/lens-app/src/state.rs`
État complet de l'application : configuration, catalogue des modules, chemin du fichier de config, et mode lecture seule.
```rust
pub struct AppState {
    config: UserConfig,
    registry: Registry,
    config_path: Option<PathBuf>,
    read_only: bool,
}
```

### [APP-07] `StateView` et `ModuleView`
**Fichier** : `crates/lens-app/src/state.rs`
Ce que l'interface reçoit : une copie en lecture de l'état, sérialisée en JSON par Tauri. L'interface ne touche jamais directement à `AppState`.
```rust
#[derive(Debug, Serialize)]
pub struct StateView {
    pub version: &'static str,
    pub glass: bool,
    pub read_only: bool,
    pub loaded_count: usize,
    pub modules: Vec<ModuleView>,
```

### [APP-08] Initialisation
**Fichier** : `crates/lens-app/src/state.rs`
Lit la configuration. Trois cas : fichier absent (premier lancement → valeurs par défaut), fichier valide (on reprend les choix de l'utilisateur), fichier illisible ou trop récent (valeurs par défaut **et lecture seule** : le fichier n'est jamais écrasé). Enregistre ensuite chaque module du catalogue et le charge selon le choix mémorisé, ou selon `default_loaded` s'il est nouveau.
```rust
let (config, read_only) = match config_path.as_deref().map(read_config) {
    Some(Ok(Some(config))) => (config, false),
    Some(Ok(None)) | None => (UserConfig::default(), false),
    Some(Err(err)) => (UserConfig::default(), true),
};
```

### [APP-09] Charger / décharger et mémoriser
**Fichier** : `crates/lens-app/src/state.rs`
Bascule la case d'un module, puis mémorise ce choix dans la configuration et la sauvegarde.
```rust
self.registry.set_loaded(id, loaded).map_err(|e| e.to_string())?;
self.config.modules.entry(id.to_owned()).or_default().loaded = loaded;
self.save()
```

### [APP-10] Glassmorphisme
**Fichier** : `crates/lens-app/src/state.rs`
Active ou désactive le glassmorphisme et sauvegarde.
```rust
pub fn set_glass(&mut self, enabled: bool) -> Result<(), String>
```

### [APP-11] Sauvegarde
**Fichier** : `crates/lens-app/src/state.rs`
N'écrit rien en mode lecture seule ou sans chemin (tests).
```rust
if self.read_only {
    return Ok(());
}
```

### [APP-12] Vue de l'état
**Fichier** : `crates/lens-app/src/state.rs`
Construit la `StateView` envoyée à l'interface, dans l'ordre du catalogue.
```rust
pub fn view(&self) -> StateView
```

### [APP-13] Lecture du fichier de configuration
**Fichier** : `crates/lens-app/src/state.rs`
`Ok(None)` si le fichier n'existe pas encore, `Err` s'il existe mais est illisible : on ne confond jamais « pas de fichier » et « fichier abîmé ».
```rust
match fs::read_to_string(path) {
    Ok(raw) => UserConfig::from_json(&raw).map(Some)...,
    Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
    Err(err) => Err(...),
}
```

### [APP-14] Écriture atomique
**Fichier** : `crates/lens-app/src/state.rs`
Écrit d'abord dans `config.json.tmp`, puis renomme. Si l'app plante ou si le courant coupe pendant l'écriture, l'ancien `config.json` reste intact.
```rust
let tmp = path.with_extension("json.tmp");
fs::write(&tmp, json)?;
fs::rename(&tmp, path)
```

### [APP-15] Accès à l'état partagé
**Fichier** : `crates/lens-app/src/commands.rs`
Verrouille le `Mutex` et exécute l'action. Si le verrou est « empoisonné » (une commande a planté en le tenant), on renvoie une erreur au lieu de faire planter l'app.
```rust
let mut guard = shared.lock().map_err(|_| "état interne indisponible".to_owned())?;
f(&mut guard)
```

### [APP-16] Commande `get_state`
**Fichier** : `crates/lens-app/src/commands.rs`
Appelée par l'interface au démarrage pour recevoir l'état complet.
```rust
#[tauri::command]
pub fn get_state(shared: Shared<'_>) -> Result<StateView, String>
```

### [APP-17] Commande `set_module_loaded`
**Fichier** : `crates/lens-app/src/commands.rs`
La case du catalogue. L'identifiant venant de l'interface est vérifié (non vide, 64 caractères max) avant d'être utilisé ; un identifiant inconnu est refusé par le catalogue.
```rust
if id.is_empty() || id.len() > MAX_ID_LEN {
    return Err("identifiant de module invalide".to_owned());
}
```

### [APP-18] Commande `set_glass`
**Fichier** : `crates/lens-app/src/commands.rs`
L'interrupteur Glassmorphisme des Paramètres.
```rust
#[tauri::command]
pub fn set_glass(shared: Shared<'_>, enabled: bool) -> Result<StateView, String>
```

### [APP-19] Pont vers Rust (interface)
**Fichier** : `crates/lens-app/ui/app.js`
Récupère la fonction `invoke` fournie par Tauri. Si la page est ouverte hors de l'application (navigateur), elle vaut `null` et un message l'explique.
```js
const invoke = window.__TAURI__ && window.__TAURI__.core ? window.__TAURI__.core.invoke : null;
```

### [APP-20] Appel d'une commande
**Fichier** : `crates/lens-app/ui/app.js`
Appelle une commande Rust et affiche l'erreur éventuelle dans le bandeau, en texte brut.
```js
const state = await invoke(command, args);
```

### [APP-21] Changement de vue
**Fichier** : `crates/lens-app/ui/app.js`
Bascule entre Studio, Catalogue et Paramètres.
```js
view.hidden = view.id !== `view-${name}`;
```

### [APP-22] Rendu du catalogue
**Fichier** : `crates/lens-app/ui/app.js`
Filtres, recherche et cartes. Tout est construit avec `createElement` et `textContent` (fonction `el`) : jamais de `innerHTML`, donc aucun texte ne peut être interprété comme du HTML.
```js
document.getElementById("grid").replaceChildren(...visible.map(renderCard));
```

### [APP-23] Bascule d'un module (interface)
**Fichier** : `crates/lens-app/ui/app.js`
Désactive l'interrupteur pendant l'appel (évite le double clic), puis réaffiche l'état renvoyé par Rust. C'est Rust qui fait foi : l'interface n'invente jamais l'état.
```js
ui.busy.add(id);
const state = await call("set_module_loaded", { id, loaded });
ui.busy.delete(id);
```

### [APP-24] Démo du Studio
**Fichier** : `crates/lens-app/ui/app.js`
Scènes, sources, outils de dessin, tranches du mélangeur et Status Bar affichés avec des données de démonstration, en attendant les crates `lens-render`, `lens-audio` et `lens-platforms`.
```js
function renderStudioDemo() {
```

### [APP-25] Démarrage de l'interface
**Fichier** : `crates/lens-app/ui/app.js`
Branche les onglets, la recherche et l'interrupteur Glassmorphisme, puis demande l'état à Rust.
```js
renderStudioDemo();
applyState(await call("get_state"));
```

### [APP-26] Client ID Twitch
**Fichier** : `crates/lens-app/src/state.rs`
Enregistre le Client ID après validation (`[COR-15]`). Une chaîne vide efface le réglage.
```rust
pub fn set_twitch_client_id(&mut self, client_id: &str) -> Result<(), String>
```

### [APP-27] Module chargé ?
**Fichier** : `crates/lens-app/src/state.rs`
Utilisé pour décider si la connexion Twitch doit tourner et quels événements transmettre.
```rust
pub fn is_loaded(&self, id: &str) -> bool
```

### [APP-28] `TwitchView`
**Fichier** : `crates/lens-app/src/platforms.rs`
Ce que l'écran Comptes reçoit : Client ID, état (`disconnected`, `pending`, `connecting`, `connected`, `paused`), pseudo, code d'activation, message d'erreur. Aucun jeton.
```rust
pub struct TwitchView { pub client_id: String, pub state: &'static str, pub login: Option<String>, pub user_code: Option<String>, pub message: Option<String> }
```

### [APP-29] `PlatformManager`
**Fichier** : `crates/lens-app/src/platforms.rs`
Tient le client HTTP, le trousseau, le canal d'événements et la phase de la connexion Twitch (`Idle`, `Pending` pendant l'activation, `Active` avec une session).
```rust
pub struct PlatformManager { http, store, sink, phase, login, message }
```

### [APP-30] Démarrer ou mettre en pause
**Fichier** : `crates/lens-app/src/platforms.rs`
La session ne tourne que si un Client ID est valide, qu'un compte est enregistré et qu'au moins un module Chat, Statistiques ou Gamebar est chargé. Sinon elle est arrêtée : règle 1 de l'architecture.
```rust
match (client_id, wanted, running) {
    (Some(client_id), true, false) => { /* démarre si un jeton est dans le trousseau */ }
    (_, false, true) | (None, _, true) => self.phase = Phase::Idle,
    _ => {}
}
```

### [APP-31] Synchroniser et prévenir l'interface
**Fichier** : `crates/lens-app/src/platforms.rs`
Appelé au démarrage, après la case d'un module et après un changement de Client ID. Émet `lens://platforms`.
```rust
pub async fn sync_and_notify(app: &AppHandle)
```

### [APP-32] Quel module reçoit quoi
**Fichier** : `crates/lens-app/src/platforms.rs`
Le chat ne passe que si le module Chat est chargé ; les stats si Statistiques ou Gamebar l'est. Règle 3 : un module n'obtient que ce dont il a besoin.
```rust
PlatformEvent::Chat { .. } => &["chat"],
PlatformEvent::Live { .. } | PlatformEvent::Stats { .. } => &["stats", "gamebar"],
```

### [APP-33] Relais des événements
**Fichier** : `crates/lens-app/src/platforms.rs`
Lit les événements des plateformes, met à jour l'état de connexion, et transmet le reste à l'interface (`lens://event`) si un module concerné est chargé.
```rust
pub fn spawn_forwarder(app: AppHandle, mut rx: mpsc::UnboundedReceiver<PlatformEvent>)
```

### [APP-34] Attente de la validation
**Fichier** : `crates/lens-app/src/platforms.rs`
Interroge Twitch à l'intervalle demandé (+5 s sur `slow_down`), jusqu'à l'accord, au refus ou à l'expiration. En cas d'accord, le jeton va dans le trousseau et la session démarre.
```rust
async fn poll_until_granted(app: AppHandle, client_id: String, auth: DeviceAuthorization)
```

### [APP-35] Commande `platforms_status`
**Fichier** : `crates/lens-app/src/platforms.rs`
État de l'écran Comptes au démarrage de l'interface.

### [APP-36] Commande `twitch_set_client_id`
**Fichier** : `crates/lens-app/src/platforms.rs`
Longueur bornée à 128 caractères avant même la validation, puis enregistrement et synchronisation.

### [APP-37] Commande `twitch_login`
**Fichier** : `crates/lens-app/src/platforms.rs`
Demande un code d'activation et lance l'attente en tâche de fond. Un second clic pendant l'attente ne relance rien.

### [APP-38] Commande `twitch_open_activation`
**Fichier** : `crates/lens-app/src/platforms.rs`
Ouvre le navigateur sur l'adresse d'activation **reçue de Twitch et vérifiée** (`[PLT-20]`). L'interface ne peut pas faire ouvrir une autre adresse.
```rust
if !is_trusted_verification_uri(&auth.verification_uri) {
    return Err("Adresse d'activation non reconnue".to_owned());
}
open::that_detached(&auth.verification_uri)
```

### [APP-39] Commande `twitch_cancel`
**Fichier** : `crates/lens-app/src/platforms.rs`
Abandonne une activation en cours.

### [APP-40] Commande `twitch_disconnect`
**Fichier** : `crates/lens-app/src/platforms.rs`
Arrête la session, révoque le jeton chez Twitch (au mieux), puis le supprime du trousseau.

### [APP-41] Ajout d'une ligne de chat
**Fichier** : `crates/lens-app/ui/app.js`
200 lignes maximum ; défilement automatique seulement si l'on était déjà en bas (on peut remonter lire sans être ramené en bas).
```js
const atBottom = list.scrollHeight - list.scrollTop - list.clientHeight < 40;
```

### [APP-42] Événements des plateformes (interface)
**Fichier** : `crates/lens-app/ui/app.js`
Chat, follow, abonnement, raid → lignes du chat ; stats et début/fin de stream → tuiles Statistiques. Tout en `textContent`.
```js
function onPlatformEvent(e) {
  switch (e.kind) {
```

### [APP-43] Tuile de statistiques
**Fichier** : `crates/lens-app/ui/app.js`
Viewers si en direct, sinon « Hors ligne » ; followers en dessous ; bordure rouge pendant le direct.
```js
tile.querySelector(".value").textContent = s.live ? nf.format(s.viewers ?? 0) : "Hors ligne";
```

### [APP-44] Carte Twitch (interface)
**Fichier** : `crates/lens-app/ui/app.js`
Affiche l'état, le code d'activation pendant l'attente, et les bons boutons. Le champ Client ID n'est pas réécrit pendant qu'on tape dedans.
```js
function renderTwitch(v) {
```

### [APP-45] Branchement de l'écran Comptes
**Fichier** : `crates/lens-app/ui/app.js`
Écoute `lens://event` et `lens://platforms`, relie les boutons aux commandes.
```js
ev.listen("lens://event", (msg) => onPlatformEvent(msg.payload));
ev.listen("lens://platforms", (msg) => renderTwitch(msg.payload));
```

### [APP-46] Entrées audio
**Fichier** : `crates/lens-app/src/state.rs`
L'entrée par défaut (`defaut`) puis les entrées ajoutées.
```rust
pub fn audio_inputs(&self) -> Vec<String>
```

### [APP-47] Tranche d'une entrée
**Fichier** : `crates/lens-app/src/state.rs`
Reconstruit la tranche depuis la configuration. Toutes les entrées réelles ont le rôle Micro pour l'instant (protection maximale).
```rust
ChannelStrip::new(id, ChannelRole::Microphone).restore(saved.fader, saved.muted, saved.buses)
```

### [APP-48] Modifier une tranche
**Fichier** : `crates/lens-app/src/state.rs`
Refuse une entrée inconnue, applique le changement à travers `ChannelStrip` (donc avec la règle du micro), puis sauvegarde.
```rust
pub fn update_strip(&mut self, id: &str, change: impl FnOnce(&mut ChannelStrip) -> Result<(), String>) -> Result<(), String>
```

### [APP-49] Ajouter / retirer une entrée
**Fichier** : `crates/lens-app/src/state.rs`
128 caractères maximum pour le nom, 7 entrées en plus de celle par défaut.

### [APP-50] `AudioManager`
**Fichier** : `crates/lens-app/src/audio.rs`
Les captures en cours et les erreurs d'ouverture.

### [APP-51] `AudioView`
**Fichier** : `crates/lens-app/src/audio.rs`
Ce que reçoit le mélangeur : audio actif ou non, périphériques disponibles, tranches (fader, coupure, bus avec verrou A1/A2), erreurs.

### [APP-52] `LevelView`
**Fichier** : `crates/lens-app/src/audio.rs`
Niveaux envoyés ~15 fois par seconde : crête, RMS et LUFS, **après fader**.

### [APP-53] Démarrer ou arrêter l'audio
**Fichier** : `crates/lens-app/src/audio.rs`
Les captures ne tournent que si « Mélangeur multi-bus » ou « Moniteur visuel » est chargé. Décharger le module ferme les périphériques.
```rust
if !want {
    manager.captures.clear();
```

### [APP-54] Thread des vumètres
**Fichier** : `crates/lens-app/src/audio.rs`
Lit les niveaux, applique fader et coupure (le LUFS suit aussi : sonie + gain du fader), et émet `lens://audio`. Ne fait rien s'il n'y a aucune capture.
```rust
let lufs = lufs.filter(|_| !strip.muted && offset.is_finite()).map(|l| l + f64::from(offset));
```

### [APP-55] Vue du mélangeur
**Fichier** : `crates/lens-app/src/audio.rs`
La liste des périphériques n'est lue que si l'audio est actif.

### [APP-56] Commande `audio_state`
**Fichier** : `crates/lens-app/src/audio.rs`
État complet du mélangeur.

### [APP-57] Commande `audio_set_fader`
**Fichier** : `crates/lens-app/src/audio.rs`
Position bornée à 100.

### [APP-58] Commande `audio_set_mute`
**Fichier** : `crates/lens-app/src/audio.rs`
Coupe ou rétablit une tranche.

### [APP-59] Commande `audio_set_route`
**Fichier** : `crates/lens-app/src/audio.rs`
Le nom du bus est vérifié (`A1`, `A2`, `B1`, `B2`) ; la règle du micro s'applique.

### [APP-60] Commande `audio_add_input`
**Fichier** : `crates/lens-app/src/audio.rs`
Le périphérique doit exister dans la liste du système avant d'être ajouté.

### [APP-61] Commande `audio_remove_input`
**Fichier** : `crates/lens-app/src/audio.rs`
L'entrée par défaut ne peut pas être retirée.

### [APP-62] Rendu du mélangeur
**Fichier** : `crates/lens-app/ui/app.js`
Une tranche par entrée : nom, vumètre, fader, valeur, bus A1/A2/B1/B2, Muet. Les boutons A1/A2 du micro sont désactivés, avec l'explication au survol. Le fader n'envoie sa valeur qu'au relâchement (`change`).

### [APP-63] Vumètres (interface)
**Fichier** : `crates/lens-app/ui/app.js`
Hauteur du vumètre de −60 à +6 dB ; liseré rouge au-dessus de −1 dB ; affiche les LUFS dès qu'ils sont disponibles.
```js
return Math.max(0, Math.min(100, ((db + 60) / 66) * 100));
```

### [APP-64] Branchement de l'audio (interface)
**Fichier** : `crates/lens-app/ui/app.js`
Écoute `lens://audio` (niveaux) et `lens://audio-changed` (un module audio vient d'être chargé ou déchargé).

### [APP-65] Lire les réglages de diffusion
**Fichier** : `crates/lens-app/src/state.rs`

### [APP-66] Enregistrer les réglages de diffusion
**Fichier** : `crates/lens-app/src/state.rs`
Validés par `[APP-68]` avant d'être écrits.

### [APP-67] `OutputManager`
**Fichier** : `crates/lens-app/src/output.rs`
Diffusion et enregistrement en cours, FFmpeg et encodeurs détectés, dernière erreur, compteurs pour calculer le débit réseau.

### [APP-68] Validation des réglages
**Fichier** : `crates/lens-app/src/output.rs`
Service connu, adresse valide (obligatoire pour Kick et Personnalisé), sources connues, résolution proposée, 30 ou 60 i/s, encodeur connu, 500 à 20 000 kb/s, débit audio proposé, chemins de 1 024 caractères max.

### [APP-69] `OutputView`
**Fichier** : `crates/lens-app/src/output.rs`
Ce que reçoit l'écran Diffusion. La clé n'y figure que masquée.

### [APP-70] `OutputStatus`
**Fichier** : `crates/lens-app/src/output.rs`
Envoyé chaque seconde pendant une diffusion/un enregistrement : durées, images/s, NET, CONG, DROP, ENC, erreur.

### [APP-71] Détection paresseuse
**Fichier** : `crates/lens-app/src/output.rs`
FFmpeg et les encodeurs ne sont détectés qu'à la première ouverture de l'écran Diffusion ou au premier démarrage (ça prend quelques secondes).

### [APP-72] Réglages → encodage
**Fichier** : `crates/lens-app/src/output.rs`
Encodeur choisi s'il est utilisable, sinon le meilleur détecté, sinon x264. Micro : nom de l'entrée par défaut (nécessaire sous Windows).

### [APP-73] Chemin de l'enregistrement
**Fichier** : `crates/lens-app/src/output.rs`
Dossier choisi, sinon Vidéos, sinon `~/Videos`, sinon le dossier de données de LENS. `output_dir` donne ce dossier (créé au besoin) ; il sert aussi aux captures d'écran (`[APP-204]`).

### [APP-74] Horodatage du fichier
**Fichier** : `crates/lens-app/src/output.rs`
Date UTC calculée sans dépendance (algorithme « jours → date civile »), ex. `LENS 2026-11-28 04-22-57 UTC.mkv`.

### [APP-75] Surveillance
**Fichier** : `crates/lens-app/src/output.rs`
Chaque seconde : photo des sorties, nettoyage d'une sortie terminée (avec son erreur), émission de `lens://output`.

### [APP-76] Calcul des métriques
**Fichier** : `crates/lens-app/src/output.rs`
NET = octets envoyés en 1 s × 8 ; CONG = part de la seconde passée bloquée à écrire sur le réseau ; DROP = images perdues / images ; ENC = retard de l'encodeur (vitesse < 1×).
```rust
status.cong_pct = (blocked as f32 / 1e9 * 100.0).clamp(0.0, 100.0);
```

### [APP-77] Commande `output_state`
**Fichier** : `crates/lens-app/src/output.rs`

### [APP-78] Commande `output_detect`
**Fichier** : `crates/lens-app/src/output.rs`
Relance la détection de FFmpeg et des encodeurs.

### [APP-79] Commande `output_save`
**Fichier** : `crates/lens-app/src/output.rs`

### [APP-80] Commande `output_set_key`
**Fichier** : `crates/lens-app/src/output.rs`
Range la clé (espaces retirés) dans le trousseau, pour le service choisi.

### [APP-81] Commande `output_clear_key`
**Fichier** : `crates/lens-app/src/output.rs`

### [APP-82] Commande `output_start_stream`
**Fichier** : `crates/lens-app/src/output.rs`
Vérifie réglages, adresse et présence de la clé, puis démarre. La clé est lue dans le trousseau au dernier moment et confiée au thread de publication.

### [APP-83] Commande `output_stop_stream`
**Fichier** : `crates/lens-app/src/output.rs`

### [APP-84] Commande `output_start_record`
**Fichier** : `crates/lens-app/src/output.rs`

### [APP-85] Commande `output_stop_record`
**Fichier** : `crates/lens-app/src/output.rs`

### [APP-86] Écran Diffusion (interface)
**Fichier** : `crates/lens-app/ui/app.js`
Remplit le formulaire (service, serveur avec l'adresse automatique en indication, clé masquée, vidéo, audio, FFmpeg).

### [APP-87] Boutons Stream / Enregistrer
**Fichier** : `crates/lens-app/ui/app.js`

### [APP-88] Statut en direct
**Fichier** : `crates/lens-app/ui/app.js`
Pastille `LIVE hh:mm:ss` / `REC hh:mm:ss` et Status Bar ENC, DROP, NET, CONG colorées avec les seuils de ta Status Bar (15/50 %, 25/60 % pour CONG).

### [APP-89] Branchement de la diffusion (interface)
**Fichier** : `crates/lens-app/ui/app.js`

### [APP-90] Compte Twitch lié ?
**Fichier** : `crates/lens-app/src/platforms.rs`
Vrai si des jetons Twitch sont dans le trousseau : l'écran Diffusion masque alors le champ de clé.

### [APP-91] Clé Twitch depuis le compte
**Fichier** : `crates/lens-app/src/platforms.rs`
Lit les jetons, relâche le verrou avant tout appel réseau, récupère la clé (`[PLT-50]`) et enregistre les jetons rafraîchis. `None` si aucun compte n'est lié.

### [APP-92] Choix de la clé au démarrage
**Fichier** : `crates/lens-app/src/output.rs`
Twitch avec compte lié → clé de l'API ; sinon → clé du trousseau. La clé n'existe qu'en mémoire jusqu'au thread de publication.

### [APP-93] Mode test Twitch
**Fichier** : `crates/lens-app/src/output.rs`
Ajoute `?bandwidthtest=true` (ou `&bandwidthtest=true`) une seule fois.

### [APP-94] `SystemLoad`
**Fichier** : `crates/lens-app/src/sysmon.rs`
Ce que la Status Bar reçoit chaque seconde : CPU, RAM (Mo et %), charge et mémoire de la carte graphique (`[APP-218]`), temps de rendu moyen d'une image, budget d'une image à la cadence de sortie, et nombre d'images répétées depuis la seconde précédente (`[APP-222]`).

### [APP-95] Charge de LENS et de ses processus
**Fichier** : `crates/lens-app/src/sysmon.rs`
Comme le Status Bar d'origine : on mesure la charge de l'application (LENS + FFmpeg + WebView), pas de toute la machine. Le CPU est ramené sur 100 % en divisant par le nombre de cœurs.

Sous Linux, la liste des processus contient aussi chaque fil d'exécution (thread) avec la mémoire de tout le processus : on les écarte (`thread_kind`), sinon la RAM était comptée des dizaines de fois (8 Go affichés sous KDE pour ~400 Mo réels).

### [APP-96] Utilisation GPU (retiré)
Remplacé par `[APP-218]` à `[APP-221]` : NVML ne voyait que les cartes NVIDIA.

### [APP-97] Surveillance système
**Fichier** : `crates/lens-app/src/sysmon.rs`
Thread qui ne mesure rien tant que le module « Status Bar » est déchargé (règle 1), puis émet `lens://system` chaque seconde. La dernière mesure est aussi gardée (`LastLoad`) pour le journal de diffusion (`[APP-223]`) ; elle est effacée quand le module est déchargé.

### [APP-98] Affichage CPU/GPU/RAM
**Fichier** : `crates/lens-app/ui/app.js`
Couleurs selon les seuils du Status Bar d'origine : 60 % (orange) et 85 % (rouge).

### [APP-99] Adresse d'un service
**Fichier** : `crates/lens-app/src/output.rs`
L'adresse saisie pour ce service si elle existe, sinon l'adresse par défaut (Twitch, YouTube). Kick et Personnalisé n'en ont pas : il faut la saisir.

### [APP-100] `Destination`
**Fichier** : `crates/lens-app/src/output.rs`
Ligne de la liste « Diffuser vers » : cochée ou non, clé présente (trousseau ou compte Twitch), adresse connue.

### [APP-101] `TargetStatus`
**Fichier** : `crates/lens-app/src/output.rs`
État par destination envoyé à l'interface. NET est la somme des destinations, CONG la pire d'entre elles, « LIVE » dès qu'une destination est connectée.

### [APP-102] Liste des destinations
**Fichier** : `crates/lens-app/ui/app.js`
Cases à cocher construites avec le DOM (aucun `innerHTML`). Cocher ou décocher enregistre aussitôt.

### [APP-103] `TwitchCall`
**Fichier** : `crates/lens-app/src/platforms.rs`
Prépare un appel Twitch : identifiant client, client HTTP, trousseau et jetons, copiés puis le verrou relâché avant tout appel réseau. `keep` enregistre les jetons rafraîchis.

### [APP-104] Nettoyage d'un message de chat
**Fichier** : `crates/lens-app/src/platforms.rs`
Retours à la ligne remplacés par des espaces, 500 caractères maximum, message vide refusé.

### [APP-105] Commande `twitch_send_chat`
**Fichier** : `crates/lens-app/src/platforms.rs`
Refusée si le module « Chat unifié » est déchargé. Le message envoyé revient ensuite par EventSub et s'affiche comme les autres.

### [APP-106] Vérification titre / catégorie / langue
**Fichier** : `crates/lens-app/src/platforms.rs`
Titre non vide de 140 caractères maximum sans retour à la ligne ; catégorie : chiffres uniquement (ou vide) ; langue : deux lettres minuscules ou `other`.

### [APP-107] Commande `twitch_channel_get`
**Fichier** : `crates/lens-app/src/platforms.rs`
Lit les infos actuelles. Refusée si le module « Informations de diffusion » est déchargé.

### [APP-108] Commande `twitch_channel_update`
**Fichier** : `crates/lens-app/src/platforms.rs`
Envoie la modification puis relit la chaîne : l'interface affiche ce que Twitch a réellement retenu.

### [APP-109] Commande `twitch_search_categories`
**Fichier** : `crates/lens-app/src/platforms.rs`
Recherche limitée à 100 caractères, recherche vide → liste vide sans appel réseau.

### [APP-110] Module Multi-diffusion
**Fichier** : `crates/lens-app/src/output.rs`
Sans le module « Multi-diffusion », seule la première destination cochée est utilisée et l'interface propose un choix unique (règle 1).

### [APP-111] Outils Twitch du Studio
**Fichier** : `crates/lens-app/ui/app.js`
Le champ de réponse et le panneau « Infos de diffusion » n'apparaissent que si le compte est connecté **et** le module correspondant chargé.

### [APP-112] Affichage des infos de chaîne
**Fichier** : `crates/lens-app/ui/app.js`
Remplit les champs avec `value` (jamais `innerHTML`). Une langue inconnue de la liste est ajoutée telle quelle pour ne pas être écrasée.

### [APP-113] Recherche de catégorie
**Fichier** : `crates/lens-app/ui/app.js`
Attend 400 ms après la dernière frappe, puis propose les résultats dans une `datalist`. Le nom choisi est retraduit en identifiant au moment d'enregistrer.

### [APP-114] Envoi du chat et des infos
**Fichier** : `crates/lens-app/ui/app.js`
Branche le formulaire de chat (Entrée pour envoyer) et le bouton « Mettre à jour ». Une catégorie tapée mais pas choisie dans la liste est refusée côté interface.

### [APP-115] Commande `audio_set_role`
**Fichier** : `crates/lens-app/src/audio.rs`
Passe une entrée en `mic` ou `line` et l'enregistre dans la configuration (`StripConfig.role`, `mic` par défaut pour les anciennes configurations).

### [APP-116] Bouton de rôle
**Fichier** : `crates/lens-app/ui/app.js`
Sous le nom de la tranche : « Entrée réelle · Micro » ou « · Ligne ». Un clic bascule. En Ligne, A1/A2 se déverrouillent.

### [APP-117] Configuration de l'écoute
**Fichier** : `crates/lens-app/src/state.rs`
Lit et enregistre `MonitorConfig` dans la configuration utilisateur.

### [APP-118] Appliquer la sortie casque
**Fichier** : `crates/lens-app/src/audio.rs`
Ne redémarre la sortie que si le réglage a changé. Une erreur (sortie débranchée) est gardée et affichée sous le bloc Bus.

### [APP-119] Envoyer le routage au moteur
**Fichier** : `crates/lens-app/src/audio.rs`
Associe chaque capture active à sa tranche et transmet le tout au moteur.

### [APP-120] `MonitorView`
**Fichier** : `crates/lens-app/src/audio.rs`
Réglage voulu, sortie réellement ouverte, et erreur éventuelle.

### [APP-121] Commande `audio_set_monitor`
**Fichier** : `crates/lens-app/src/audio.rs`
Vérifie que la sortie existe, enregistre puis resynchronise l'audio.

### [APP-122] Bloc Bus
**Fichier** : `crates/lens-app/ui/app.js`
Vumètres des quatre bus (`bus:A1`… dans l'événement `lens://audio`), case « Casque (A1) » et choix de la sortie.

### [APP-123] `StreamJournal`
**Fichier** : `crates/lens-app/src/journal.rs`
Journal de diffusion : un fichier CSV par stream dans le dossier des journaux de LENS (`…/logs/diffusion`), les 10 derniers sont gardés. En-tête : réglages (définition, débits, encodeur, sources), jamais la clé ni l'adresse.

### [APP-124] Ligne du journal
**Fichier** : `crates/lens-app/src/journal.rs`
Chaque seconde et par destination : images/s et vitesse de FFmpeg, images perdues, connexion, débit réellement envoyé, horodatage vidéo et audio envoyé, paquets ignorés en attendant une image clé, reconnexions. Si l'horodatage avance moins vite que `temps_s` alors que le débit grimpe, c'est l'encodage ou la capture qui prend du retard ; si l'horodatage suit mais que le débit fait des pics, c'est l'envoi.

### [APP-125] Commande `output_open_journals`
**Fichier** : `crates/lens-app/src/output.rs`
Ouvre le dossier des journaux (bouton « Journaux de diffusion » dans Paramètres › Diffusion).

### [APP-126] Commande `output_preview`
**Fichier** : `crates/lens-app/src/output.rs`
Lance ou arrête l'aperçu seul. Démarrer un stream ou un enregistrement arrête l'aperçu seul : la source n'est jamais capturée deux fois, et l'aperçu continue depuis le stream.

### [APP-127] Diffusion de l'aperçu vers l'interface
**Fichier** : `crates/lens-app/src/output.rs`
Toutes les 8 ms (pour suivre 30 ou 60 images/s), prend la dernière image (stream, sinon enregistrement, sinon aperçu seul) et l'envoie sur `lens://preview` si elle est nouvelle, en `data:image/jpeg;base64,…`.

### [APP-128] Base64
**Fichier** : `crates/lens-app/src/base64.rs`
Encodage Base64 (RFC 4648), testé avec les vecteurs officiels. Écrit à la main pour éviter une dépendance.

### [APP-129] Aperçu dans le panneau Programme
**Fichier** : `crates/lens-app/ui/app.js`
Bouton « Aperçu » ; l'image n'est acceptée que si c'est bien un JPEG en `data:` (la CSP n'autorise que `self` et `data:` pour les images).

### [APP-145] Source existante
**Fichier** : `crates/lens-app/ui/scenes.js`
Sous-menu « Ajouter une source › Source existante » : toutes les sources déjà créées (écran, webcam…), triées par nom, cochées si déjà dans la scène. Les ajouter crée une référence : même capture, réglages et filtres partagés, comme dans OBS.

### [APP-130] Scènes dans l'état
**Fichier** : `crates/lens-app/src/state.rs`
Lit les scènes (réparées par `[COR-36]`), applique une opération sur une copie puis enregistre : si l'opération est refusée, rien ne change.

### [APP-131] `SceneCatalog`
**Fichier** : `crates/lens-app/src/scenes.rs`
Ce que l'interface doit savoir pour construire ses menus : types de sources, filtres et leurs paramètres, modes de fusion, filtres de mise à l'échelle.

### [APP-132] Commande `scenes_catalog`
### [APP-133] Commande `scenes_state`
### [APP-134] Commande `scenes_apply`
**Fichier** : `crates/lens-app/src/scenes.rs`
Une seule commande de modification, qui reçoit une `SceneOp` typée : une opération inconnue ou mal formée est refusée par serde avant même d'arriver au cœur.

### [APP-135] Envoi d'une opération
**Fichier** : `crates/lens-app/ui/scenes.js`
Envoie l'opération et redessine avec ce que renvoie le cœur (jamais d'état deviné côté interface).

### [APP-136] Menu contextuel
**Fichier** : `crates/lens-app/ui/scenes.js`
Menus et sous-menus façon OBS, construits avec le DOM ; se ferme au clic ailleurs ou avec Échap ; reste dans la fenêtre.

### [APP-137] Fenêtre de saisie
**Fichier** : `crates/lens-app/ui/scenes.js`
Petite fenêtre modale pour nommer une scène ou une source (Entrée pour valider, Échap pour annuler).

### [APP-138] Menu « Ordonner »
**Fichier** : `crates/lens-app/ui/scenes.js`

### [APP-139] Ajout d'une source
**Fichier** : `crates/lens-app/ui/scenes.js`
Demande le nom, ajoute la source en haut de la scène active puis ouvre ses propriétés, comme OBS.

### [APP-140] Propriétés d'une source
**Fichier** : `crates/lens-app/ui/scenes.js`
Formulaire construit selon le type de source.

### [APP-141] Transformation
**Fichier** : `crates/lens-app/ui/scenes.js`
Position, taille, rotation, retournements et rognage en chiffres.

### [APP-142] Filtres
**Fichier** : `crates/lens-app/ui/scenes.js`
Ajouter, activer, ordonner, supprimer ; un curseur par paramètre, enregistré au relâchement.

### [APP-143] Listes Scènes et Sources
**Fichier** : `crates/lens-app/ui/scenes.js`
Clic : activer ; double-clic : renommer la scène / propriétés de la source ; clic droit : menu ; F2 : renommer ; Suppr : supprimer ; Ctrl+C / Ctrl+V : copier / coller une source. Œil pour masquer, cadenas pour verrouiller.

### [APP-144] Démarrage des scènes
**Fichier** : `crates/lens-app/ui/scenes.js`
Charge le catalogue et les scènes, ajoute les boutons « + » et les menus sur le fond des panneaux.

### [APP-146] `ProgramSettings`
**Fichier** : `crates/lens-app/src/program.rs`
Définition, images/s, FFmpeg et options de capture pour le compositeur.

### [APP-147] `Program`
**Fichier** : `crates/lens-app/src/program.rs`
Le moteur du programme : un seul thread de rendu, qui alimente tous les FFmpeg qui en ont besoin (aperçu, stream, enregistrement).

### [APP-148] Brancher une sortie
**Fichier** : `crates/lens-app/src/program.rs`
Ajoute une entrée d'images et démarre le thread s'il ne tournait pas. Il s'arrête tout seul quand plus aucune sortie n'est ouverte (règle 1 : rien ne tourne pour rien).

### [APP-149] Empreinte d'une source
**Fichier** : `crates/lens-app/src/program.rs`
Si les propriétés d'une source changent (autre écran, autre fichier, autre couleur), elle est rechargée.

### [APP-150] Chargement d'une source
**Fichier** : `crates/lens-app/src/program.rs`
Couleur et image : une fois. Écran, fenêtre, webcam, média : une capture FFmpeg. Seules les sources visibles de la scène active sont capturées ; une source masquée ou d'une autre scène est arrêtée.

### [APP-151] Boucle du programme
**Fichier** : `crates/lens-app/src/program.rs`
Calée sur l'horloge : à 30 i/s, après 10 s il doit y avoir 300 images envoyées. Si le rendu prend du retard, la dernière image est répétée pour rattraper : l'horodatage reste aligné sur le temps réel (la leçon du « unstable » de Twitch). Recharge les scènes toutes les 250 ms : un changement de scène ou de réglage se voit presque tout de suite.

### [APP-152] Alimenter un FFmpeg
**Fichier** : `crates/lens-app/src/output.rs`
Quand la source vidéo est « Scène active », chaque travail lancé (aperçu, stream, enregistrement) reçoit les images du compositeur.

### [APP-156] Données des modules
**Fichier** : `crates/lens-app/src/overlay.rs`
Gardées en mémoire seulement (30 messages, 10 activités), jamais écrites sur le disque.

### [APP-157] Enregistrement d'un événement
**Fichier** : `crates/lens-app/src/overlay.rs`
Appelé seulement pour les événements déjà autorisés (module chargé). Les textes viennent d'`ExternalText` et sont dessinés comme du texte, jamais interprétés.

### [APP-158] Commande `set_utc_offset`
**Fichier** : `crates/lens-app/src/overlay.rs`
L'interface donne le décalage horaire du système au démarrage (sans dépendance de fuseau horaire côté Rust). Borné à ±14 h.

### [APP-159] Date et heure locales
**Fichier** : `crates/lens-app/src/overlay.rs`
Calcul du calendrier à partir du nombre de jours depuis 1970 (algorithme « civil from days »), noms de jours et de mois en français.

### [APP-160] Photo des données
**Fichier** : `crates/lens-app/src/overlay.rs`
Avec un numéro de version : le moteur ne redessine un module que si les données, l'heure (à la minute) ou la durée ont changé, ou pendant une animation (`[APP-280]`).

### [APP-161] Sources dessinées
**Fichier** : `crates/lens-app/src/program.rs`
Texte et modules sont dessinés à la taille de leur cadre dans la définition de sortie, puis redessinés seulement quand leur « clé » change (texte, taille, données, heure, module chargé ou non).

### [APP-162] Durée du stream
**Fichier** : `crates/lens-app/src/output.rs`

### [APP-153] Cache des périphériques audio
**Fichier** : `crates/lens-app/src/audio.rs`
La liste des entrées et sorties est relue au plus toutes les 30 s (ou si un nom demandé n'y figure pas). Sous Linux, chaque relecture fait tester tous les périphériques ALSA, qui écrivent des dizaines d'erreurs sans gravité dans le terminal ; avant, ça arrivait à chaque mouvement de fader.

### [APP-154] Liste des périphériques en ligne de commande
**Fichier** : `crates/lens-app/src/audio.rs`
`lens --list-audio-devices` écrit la liste des entrées et sorties en JSON puis s'arrête, sans ouvrir de fenêtre.

### [APP-155] Liste silencieuse sous Linux
**Fichier** : `crates/lens-app/src/audio.rs`
Sous Linux, LENS se relance lui-même avec `--list-audio-devices` en jetant ses messages d'erreur : les dizaines de lignes « ALSA lib … » restent dans ce processus jetable au lieu de remplir le terminal. Seuls des noms courts sans caractères de contrôle sont acceptés en retour. Si ça échoue, on revient à la liste directe.

### [APP-163] Session Wayland
**Fichier** : `crates/lens-app/src/program.rs`
Sous Wayland (KDE Plasma 6, GNOME récents), `x11grab` ne voit qu'un écran noir avec le curseur : la sécurité de Wayland interdit de lire l'écran sans passer par le « portail » du bureau. LENS le détecte et passe alors par le portail (`[APP-167]` à `[APP-172]`) pour les sources Capture d'écran et Capture de fenêtre.

### [APP-164] Image d'attente
**Fichier** : `crates/lens-app/src/program.rs`
Une source sans contenu (image pas encore choisie, capture impossible, Wayland) s'affiche quand même, sous forme d'encadré à son nom avec la marche à suivre : on voit toujours ce qu'on vient d'ajouter.

### [APP-165] Commande `pick_file`
**Fichier** : `crates/lens-app/src/scenes.rs`
Ouvre la fenêtre « Ouvrir un fichier » du système (plugin officiel Tauri), filtrée sur les images ou sur les vidéos et sons. C'est Rust qui ouvre la fenêtre : l'interface n'a aucun accès direct aux fichiers. Le chemin choisi est vérifié (longueur, caractères).

### [APP-166] Bouton « Parcourir… »
**Fichier** : `crates/lens-app/ui/scenes.js`
À côté du champ chemin des sources Image et Média ; le chemin reste modifiable à la main.

### [APP-167] `PortalState`
**Fichier** : `crates/lens-app/src/portal.rs`
État d'une demande de capture Wayland : en attente de la réponse de l'utilisateur, prête, ou refusée (avec le message à afficher dans la source).
```rust
pub enum PortalState { Waiting, Ready(PortalCapture), Failed(String) }
```

### [APP-168] `PortalCapture`
**Fichier** : `crates/lens-app/src/portal.rs`
Une capture accordée : le flux d'images lu depuis GStreamer et la session du portail. Tant que la structure vit, la session reste ouverte ; la supprimer (source masquée, retirée, changement de scène) arrête GStreamer et le partage.
```rust
pub struct PortalCapture { pub feed: CaptureFeed, _session: Session<Screencast> }
```

### [APP-169] `gst_args`
**Fichier** : `crates/lens-app/src/portal.rs`
Arguments de `gst-launch-1.0` : `pipewiresrc` lit le flux PipeWire reçu sur l'entrée standard (`fd=0`), le convertit en RGBA à la taille et à la cadence du programme, puis l'écrit sur la sortie standard (`fdsink fd=1`). C'est le même format brut que les captures FFmpeg, donc `CaptureFeed` le lit sans changement. GStreamer est utilisé ici parce que FFmpeg ne sait pas lire PipeWire sur les versions livrées par Ubuntu.
```rust
"pipewiresrc", "fd=0", &format!("path={node}"), …, "fdsink", "fd=1", "sync=false"
```

### [APP-170] `request`
**Fichier** : `crates/lens-app/src/portal.rs`
Demande la capture au portail `org.freedesktop.portal.ScreenCast` (crate `ashpd`) dans un fil séparé : la fenêtre de choix du système peut rester ouverte longtemps sans bloquer le rendu. Étapes : créer une session, choisir écran ou fenêtre (curseur inclus), démarrer, récupérer le numéro du flux PipeWire, ouvrir le descripteur PipeWire et le donner à GStreamer comme entrée standard (`Stdio::from(fd)`, sans `unsafe`). Rien n'est mémorisé : chaque ouverture de la source redemande l'autorisation, l'utilisateur garde la main.
```rust
let fd = proxy.open_pipe_wire_remote(&session, Default::default()).await?;
cmd.args(gst_args(node, width, height, fps)).stdin(Stdio::from(fd));
```

### [APP-171] `Feed`
**Fichier** : `crates/lens-app/src/program.rs`
Ce qui alimente une source chargée : rien (couleur, image, texte, module), une capture FFmpeg, ou une demande au portail Wayland.

### [APP-172] `pump_feed`
**Fichier** : `crates/lens-app/src/program.rs`
À chaque image du programme, envoie au compositeur la dernière image reçue si elle a changé. Pour le portail : tant que l'utilisateur n'a pas répondu, l'encadré « En attente d'autorisation » reste affiché ; en cas de refus ou d'outil manquant, le message s'affiche une seule fois dans la source.

### [APP-178] Commande `audio_add_system`
**Fichier** : `crates/lens-app/src/audio.rs`
Ajoute « Son du PC » (sans argument) ou une application (nom ou chemin d'exécutable, réduit au nom).

### [APP-179] Commande `audio_running_apps`
**Fichier** : `crates/lens-app/src/audio.rs`
Liste les applis qui jouent du son, pour la fenêtre de choix.

### [APP-180] `mixer_audio`
**Fichier** : `crates/lens-app/src/audio.rs`
Si le mélangeur tourne, le stream et l'enregistrement prennent leur son dans le mélangeur LENS (B1 et B2). Sinon, comme avant, FFmpeg capte directement le micro par défaut.

### [APP-181] Fenêtre « Capter le son d'une application »
**Fichier** : `crates/lens-app/ui/app.js`
Liste des applis qui jouent du son, plus un champ « par son exécutable » avec **Parcourir…** pour une appli pas encore lancée.

### [APP-182] Badge d'écoute
**Fichiers** : `crates/lens-app/src/program.rs`, `crates/lens-app/ui/app.js`
Le moteur du Programme envoie `lens://input-listening` (vrai / faux) quand l'écoute démarre ou s'arrête, et faux quand le Programme s'arrête. L'interface affiche alors le badge jaune « Écoute clavier · souris · manette ».

### [APP-183] Commande `input_keys`
**Fichier** : `crates/lens-app/src/scenes.rs`
Renvoie à l'interface la liste des touches colorables pour un format et une disposition (`[INP-13]`).

### [APP-184] Propriétés de l'Input Display
**Fichier** : `crates/lens-app/ui/scenes.js`
Format, disposition (formats clavier), modèle de manette (format Manette), souris affichée ou non, couleurs Fond / Texte / Appui, et jusqu'à 6 couleurs avec leur ruban de touches (ou de boutons de manette) : un clic ajoute ou retire une touche, et l'enlève des autres couleurs (une touche n'a qu'une couleur). Le ruban se met à jour quand on change de format, de disposition ou de modèle.

### [APP-185] `ffmpeg_for`
**Fichier** : `crates/lens-app/src/output.rs`
Chemin de FFmpeg déjà détecté par la diffusion, ou recherché à la volée.

### [APP-186] Commande `video_devices`
**Fichier** : `crates/lens-app/src/scenes.rs`
Renvoie les caméras à l'interface (`[OUT-67]`), sans bloquer l'interface pendant que FFmpeg les cherche.

### [APP-187] Caméra par défaut
**Fichier** : `crates/lens-app/src/program.rs`
Une source Webcam sans caméra choisie prend la première caméra trouvée, au lieu d'afficher « Source non prise en charge ».

### [APP-188] Choix de la caméra
**Fichier** : `crates/lens-app/ui/scenes.js`
Liste déroulante des caméras détectées dans les propriétés de la source Webcam ; « Saisir à la main… » reste possible, et une caméra débranchée reste affichée avec « (introuvable) ».


### [APP-189] Transitions dans le moteur du Programme
**Fichier** : `crates/lens-app/src/program.rs`
Quand la scène à l'antenne change (clic hors mode studio, ou bouton Transition), le moteur lance la transition choisie (sauf Coupe ou durée 0). Pendant la transition, les sources des deux scènes restent chargées ; ensuite, celles de l'ancienne scène s'arrêtent.

### [APP-190] Image de l'aperçu studio
**Fichier** : `crates/lens-app/src/program.rs`
En mode studio, si la scène en aperçu n'est pas celle à l'antenne, le moteur la dessine en petit environ 15 fois par seconde, la compresse en JPEG et l'envoie à l'interface (`lens://studio-preview`). Ses sources sont chargées en plus de celles du programme ; sorti du mode studio, plus rien n'est dessiné en double.

### [APP-191] Mode studio dans l'interface
**Fichier** : `crates/lens-app/ui/scenes.js`
Bouton **Mode studio** : deux écrans côte à côte, « Aperçu — prochaine scène » (bord bleu) et « Programme — à l'antenne » (bord rouge). La liste des scènes montre la scène en aperçu (surlignée) et celle à l'antenne (trait rouge). Les sources affichées et l'édition à la souris s'appliquent à la scène en aperçu : on prépare sans toucher au direct. **Transition ▶** envoie l'aperçu à l'antenne ; le type et la durée se règlent à côté, mode studio ou non.
### [APP-192] Suivi des projecteurs
**Fichier** : `crates/lens-app/src/projector.rs`
État partagé : nombre de fenêtres Multiview ouvertes (le moteur ne dessine les vignettes que s'il y en a au moins une) et compteur qui donne un nom unique à chaque fenêtre de projecteur.
```rust
#[derive(Default)]
pub struct Views {
    multiview: AtomicUsize,
    counter: AtomicU32,
}
```

### [APP-193] Liste des écrans
**Fichier** : `crates/lens-app/src/projector.rs`
Commande `projector_monitors` : renvoie les écrans branchés (numéro, nom, définition) pour le sous-menu « Plein écran : … ».

### [APP-194] Ouverture d'un projecteur
**Fichier** : `crates/lens-app/src/projector.rs`
Commande `projector_open(kind, monitor)` : ouvre `projector.html?vue=…` (`program`, `preview` ou `multiview`) dans une nouvelle fenêtre `projecteur-…`. Avec un écran choisi, la fenêtre s'y place et passe en plein écran. Une fenêtre Multiview incrémente le compteur à l'ouverture et le décrémente à sa fermeture.
```rust
let label = format!("projecteur-{kind}-{n}");
let url = WebviewUrl::App(format!("projector.html?vue={kind}").into());
```
Les fenêtres `projecteur-*` n'ont que les permissions de base (`capabilities/projector.json`).

### [APP-195] Plein écran d'un projecteur
**Fichier** : `crates/lens-app/src/projector.rs`
Commande `projector_fullscreen(on)` : bascule le plein écran de la fenêtre qui l'appelle (`on` absent) ou le force (`on` vrai/faux).
```rust
let on = match on {
    Some(on) => on,
    None => !window.is_fullscreen().map_err(|e| e.to_string())?,
};
```

### [APP-196] Vignettes du Multiview
**Fichier** : `crates/lens-app/src/program.rs`
Quand un Multiview est ouvert, le moteur dessine une scène en petit toutes les 80 ms, chacune son tour (8 scènes au plus), et l'envoie en JPEG (`lens://multiview` : scène + image). Les sources de toutes ces scènes restent chargées tant que le Multiview est ouvert : c'est ce qui coûte du processeur.
```rust
let scene = collection.scenes[multi_next % count].id;
multi_next = (multi_next + 1) % count;
```

### [APP-197] Fenêtre de projecteur
**Fichier** : `crates/lens-app/ui/projector.js`
Une seule vue (Programme ou Aperçu studio) en plein cadre, ou le Multiview : Aperçu et Programme en haut, une vignette par scène en dessous (bord rouge = à l'antenne, bleu = en aperçu). Clic sur une vignette : la scène passe en aperçu en mode studio, à l'antenne sinon. Double-clic ou F11 : plein écran ; Échap : en sortir. La liste suit les changements de scènes (`lens://scenes-changed`).

### [APP-198] Menu Projecteur
**Fichier** : `crates/lens-app/ui/scenes.js`
Bouton **Projecteur ▾** à côté de Transition : Programme, Aperçu studio ou Multiview, chacun « Dans une fenêtre » ou en plein écran sur l'un des écrans listés (`[APP-193]`).
### [APP-199] Menus des groupes
**Fichier** : `crates/lens-app/ui/scenes.js`
Clic droit sur une source › **Groupe** : « Nouveau groupe avec cette source », ou « Grouper la sélection » quand plusieurs sources sont choisies (Ctrl+clic, raccourci Ctrl+G), « Mettre dans » un autre groupe, « Sortir du groupe ». Clic droit sur un groupe : ordonner, replier, masquer, verrouiller, renommer (F2), dégrouper, supprimer avec son contenu (Suppr).

### [APP-200] Groupes dans la liste des sources
**Fichier** : `crates/lens-app/ui/scenes.js`
Une ligne par groupe (▾/▸ pour replier, œil, cadenas, nombre de sources), ses sources en retrait dessous. Une source dans un groupe masqué apparaît grisée.

### [APP-201] Groupe dans le Programme
**Fichier** : `crates/lens-app/ui/scenes.js`
Un clic sur une source d'un groupe sélectionne le groupe (cadre bleu autour de tous ses membres) ; Ctrl+clic sélectionne la source seule. Déplacer ou redimensionner le cadre envoie `transform_group` ([COR-52]) ; les flèches déplacent le groupe, Suppr le supprime.

### [APP-202] Demande de capture
**Fichier** : `crates/lens-app/src/program.rs`
`Program::request_shot(scene, chemin)` dépose une demande dans la file du moteur et renvoie un canal pour la réponse. Refusé si le moteur ne tourne pas (ni Aperçu, ni stream, ni enregistrement) : il n'y a alors aucune source chargée à photographier. Si le moteur s'arrête, les demandes en attente reçoivent une erreur.
```rust
pub struct Shot {
    scene: u32,
    path: PathBuf,
    since: Instant,
    reply: mpsc::Sender<Result<PathBuf, String>>,
}
```

### [APP-203] Prise de la capture
**Fichier** : `crates/lens-app/src/program.rs`
Tant qu'une demande attend, les sources de sa scène sont chargées comme celles du programme. Après 400 ms (le temps que les captures et vidéos envoient leurs premières images), la scène est dessinée en pleine définition de sortie, juste après l'image du programme, puis enregistrée en PNG dans un fil à part pour ne pas ralentir le direct.
```rust
let (ready, wait): (Vec<Shot>, Vec<Shot>) =
    list.drain(..).partition(|s| s.since.elapsed() >= SHOT_WARMUP);
```

### [APP-204] Commande `scene_screenshot`
**Fichier** : `crates/lens-app/src/scenes.rs`
Capture de la scène demandée (ou de celle à l'antenne si aucune) dans le dossier d'enregistrement (`[APP-73]`), nommée `LENS <scène> <date> UTC.png`. Les caractères interdits dans un nom de fichier sous Windows sont remplacés par « - ». Renvoie le chemin du fichier ; abandon au bout de 10 s.

### [APP-205] Capture dans l'interface
**Fichier** : `crates/lens-app/ui/scenes.js`
Clic droit sur une scène › **Capture d'écran** ; clic droit sur une zone vide du Programme › **Capture d'écran de la scène** (celle qu'on édite) ou **du programme** (celle à l'antenne). Un message en bas à droite donne le chemin du fichier pendant 4 s.

### [APP-206] Réglages de l'apparence
**Fichier** : `crates/lens-app/src/state.rs`
`set_appearance` enregistre fond et réglages du verre, bornés par `[COR-56]` ; la couleur d'accent et le nom de l'image ne se changent pas par là. `wallpaper_path` donne le chemin complet de l'image s'il existe encore.

### [APP-207] Image de fond personnelle
**Fichier** : `crates/lens-app/src/state.rs`
L'image choisie (JPEG, PNG, WebP ou AVIF, 40 Mo au plus) est copiée dans le dossier de configuration sous le nom `background-<horodatage>.<ext>`, puis les anciennes copies sont supprimées. Choisir une image active le verre dépoli. « Retirer l'image » supprime la copie et revient à la Nébuleuse. Repris de BLAST (`[APP-39]`, `[APP-40]` de BLAST).
```rust
let name = format!("background-{stamp}.{ext}");
fs::copy(source, dir.join(&name)).map_err(|e| format!("copie impossible : {e}"))?;
```

### [APP-208] Commandes de l'apparence
**Fichier** : `crates/lens-app/src/commands.rs`
`set_appearance`, `pick_wallpaper` (fenêtre de choix de fichier, puis `[APP-207]`), `clear_wallpaper`. L'interface lit l'image par le protocole `asset:` de Tauri, limité aux fichiers `$APPCONFIG/background-*` (`tauri.conf.json`, et `img-src` de la CSP).

### [APP-209] Fonds fournis
**Fichier** : `crates/lens-app/ui/style.css`
Chaque fond fourni est une variable `--wallpaper` (dégradés), choisie par `body[data-wallpaper=…]` ; une image personnelle remplace la variable. Le fond est recouvert d'un voile noir d'opacité `--glass-dim` ; les panneaux utilisent `--glass-alpha` et `--glass-blur`.

### [APP-210] Apparence dans les Paramètres
**Fichier** : `crates/lens-app/ui/app.js`
Paramètres › Apparence : vignettes des fonds (plus « Mon image » s'il y en a une), « Choisir une image… », « Retirer l'image », et trois curseurs Flou, Opacité des panneaux, Assombrir le fond. L'effet est immédiat ; l'enregistrement part 300 ms après le dernier mouvement.

### [APP-211] `PreviewFlags`
**Fichier** : `crates/lens-app/src/program.rs`
Aperçu du programme dans l'interface : allumé ou non, images par seconde et largeur (réglages de Paramètres › Diffusion). La hauteur suit le format de la sortie.

### [APP-212] `Program::set_preview`
**Fichier** : `crates/lens-app/src/program.rs`
Allume ou coupe l'aperçu **sans toucher au stream ni à l'enregistrement**. Sans sortie active, allumer l'aperçu démarre le moteur seul, qui ne dessine alors qu'au rythme de l'aperçu. Si une sortie arrive avec d'autres réglages (définition, images/s), le moteur redémarre avec les nouveaux (`Exit::Restart`).

### [APP-213] Boucle du moteur
**Fichier** : `crates/lens-app/src/program.rs`
À chaque tour : une image pour les sorties si elle est due (NV12, une copie par sortie), un aperçu réduit si l'aperçu est allumé et dû. L'aperçu studio suit l'interrupteur Aperçu ; le multiview garde son propre rythme. Le moteur s'arrête quand il n'y a plus ni sortie ni aperçu.

### [APP-214] Encodage JPEG de l'aperçu
**Fichier** : `crates/lens-app/src/program.rs`
L'aperçu réduit est encodé en JPEG dans un fil à part ; s'il est encore occupé, l'image suivante est sautée au lieu de ralentir le moteur.

### [APP-215] Bouton Aperçu
**Fichier** : `crates/lens-app/src/output.rs`
Avec la scène comme source vidéo, le bouton Aperçu pilote `[APP-212]` et reste utilisable pendant un stream ou un enregistrement. Les autres sources vidéo (mire, capture directe) gardent l'aperçu par FFmpeg.

### [APP-216] Captures à la taille affichée
**Fichier** : `crates/lens-app/src/program.rs`
Une capture d'écran ou de fenêtre est demandée à FFmpeg à la taille où elle est vraiment affichée, par paliers de 25 % de la sortie (25, 50, 75 ou 100 %). Après un redimensionnement, le changement n'est appliqué qu'au bout de 1,5 s de stabilité, et l'ancienne image reste affichée pendant le redémarrage de la capture. Une source recadrée reste en pleine taille, car le recadrage est compté en pixels de la capture.
```rust
let f = (t.width.abs() / lens_core::CANVAS_W).max(t.height.abs() / lens_core::CANVAS_H);
largest = largest.max(f);
...
((largest * 4.0).ceil() / 4.0).clamp(0.25, 1.0)
```

### [APP-217] `EngineStats`
**Fichier** : `crates/lens-app/src/program.rs`
Compteurs du moteur, lus sans verrou : images dessinées, temps total passé à les dessiner et à les lire sur la carte, images répétées (quand le moteur prend du retard, la même image est envoyée plusieurs fois à FFmpeg pour garder la cadence : c'est la saccade qu'on voit en live), cadence de sortie.

### [APP-218] `GpuLoad`
**Fichier** : `crates/lens-app/src/gpumon.rs`
Charge de la carte graphique (moteur le plus occupé, en %), mémoire vidéo de LENS et de ses FFmpeg (Windows), mémoire vidéo utilisée sur toute la carte, et capacité quand elle est connue.

### [APP-219] `engine_busy`
**Fichier** : `crates/lens-app/src/gpumon.rs`
Comme le Gestionnaire des tâches de Windows : les compteurs sont donnés par processus et par moteur de la carte (3D, copie, encodage vidéo…). On additionne par carte (`luid`) et par type de moteur, puis on garde le plus chargé.
```rust
*per_engine.entry((luid, kind)).or_default() += pct;
...
per_engine.values().max()
```

### [APP-220] `Probe`
**Fichier** : `crates/lens-app/src/gpumon.rs`
Source des mesures, choisie une fois : compteurs de performance de Windows (toutes marques de carte), sinon NVML (NVIDIA), sinon les fichiers du pilote Linux `amdgpu` (`gpu_busy_percent`, `mem_info_vram_used`, `mem_info_vram_total`). Sans rien de tout ça, GPU et VRAM affichent « — ».

### [APP-221] Compteurs Windows
**Fichier** : `crates/lens-app/src/gpumon.rs`
Trois requêtes WMI par seconde, par la crate `wmi` : `GPUEngine` (charge), `GPUProcessMemory` (mémoire dédiée par processus, filtrée sur LENS et ses enfants) et `GPUAdapterMemory` (mémoire dédiée de la carte). Les nombres 64 bits arrivent parfois en texte : ils sont lus dans les deux formes.

### [APP-222] Écart entre deux mesures
**Fichier** : `crates/lens-app/src/sysmon.rs`
Chaque seconde : temps de rendu moyen = temps cumulé ÷ images dessinées depuis la mesure précédente ; images répétées depuis la mesure précédente ; budget d'une image = 1 000 ÷ cadence.

### [APP-223] Colonnes système du journal
**Fichier** : `crates/lens-app/src/journal.rs`
Le journal de diffusion (une ligne par seconde) gagne `cpu_lens_pct`, `gpu_pct`, `vram_lens_mo`, `vram_carte_mo`, `ram_lens_mo`, `rendu_ms` et `images_repetees`, alignées sur `temps_s` : on peut retrouver dans le CSV ce que montraient les graphiques au moment d'un problème. Vides si le module Status Bar est déchargé.

### [APP-224] Historique de la Status Bar
**Fichier** : `crates/lens-app/ui/app.js`
Chaque indicateur garde ses 60 dernières mesures (une par seconde) et les dessine en barres, sur 30 ou 60 s (bouton sous « Status Bar », choix gardé). Couleur de chaque barre selon les seuils ; barre grise quand il n'y a pas de mesure (hors live pour ENC, DROP, NET, CONG). Au survol : explication, détail de la dernière mesure, et min/moyenne/max sur la durée affichée. Le bouton **Journaux** ouvre le dossier des journaux CSV.
- **RENDU** : barre pleine = tout le temps d'une image est passé à dessiner ; rouge dès qu'une image a dû être répétée.
- **VRAM** : rapportée à la capacité de la carte quand elle est connue, sinon au maximum de la période.
- **ENC/DROP** : la moindre perte se voit (15 % de hauteur au minimum), barre pleine à 50 %.

### [APP-225] Style des graphiques
**Fichier** : `crates/lens-app/ui/style.css`
Une colonne de barres par seconde, 22 px de haut, vert/jaune/rouge selon le niveau, comme dans la maquette d'origine.

### [APP-226] `scenes::apply`
**Fichier** : `crates/lens-app/src/scenes.rs`
Un seul chemin pour modifier les scènes, que l'ordre vienne de l'interface ou d'Aura : applique l'opération, prévient l'interface (`lens://scenes-changed`) puis Aura (`[APP-230]`). `shoot` fait de même pour les captures d'une scène.

### [APP-227] `AuraState`
**Fichier** : `crates/lens-app/src/aura.rs`
Serveur en cours, réglages avec lesquels il tourne, dernière erreur, nombre de clients, et dernières valeurs connues (sorties, pistes audio) pour ne prévenir les clients que de ce qui a changé.

### [APP-228] `AuraView`
**Fichier** : `crates/lens-app/src/aura.rs`
Ce que l'interface affiche : activé, module chargé, port, réseau local, mot de passe présent (jamais le mot de passe), adresse d'écoute, clients, erreur.

### [APP-229] `aura::sync`
**Fichier** : `crates/lens-app/src/aura.rs`
Démarre, redémarre ou arrête le serveur selon le module Aura Link (règle 1 : déchargé, rien ne tourne), les réglages et le mot de passe. Par défaut, écoute seulement sur `127.0.0.1`. Ouvrir au réseau local exige un mot de passe.

### [APP-230] Événements de scènes
**Fichier** : `crates/lens-app/src/aura.rs`
Compare les scènes avant et après chaque opération : `SceneCreated`, `SceneRemoved`, `SceneNameChanged`, `SceneListChanged`, `CurrentProgramSceneChanged`, `CurrentPreviewSceneChanged`, `StudioModeStateChanged`, et pour les sources `InputCreated`, `InputRemoved`, `InputNameChanged`.

### [APP-231] Événements audio
**Fichier** : `crates/lens-app/src/aura.rs`
Après chaque changement du mélangeur : `InputMuteStateChanged`, `InputVolumeChanged` (en gain linéaire et en dB), `InputCreated`, `InputRemoved`, `InputNameChanged`.

### [APP-232] Événements de sortie
**Fichier** : `crates/lens-app/src/aura.rs`
Chaque seconde, avec l'état des sorties : `StreamStateChanged` et `RecordStateChanged` quand le stream ou l'enregistrement démarre ou s'arrête. Le dernier état sert aussi à `GetStreamStatus` et `GetRecordStatus`.

### [APP-233] `LensHost`
**Fichier** : `crates/lens-app/src/aura.rs`
Traduction des requêtes obs-websocket vers LENS :
- **Scènes** : liste (dans l'ordre d'OBS, du bas vers le haut), scène à l'antenne, aperçu et mode studio, transition studio.
- **Sorties** : état, démarrage, arrêt et bascule du stream et de l'enregistrement.
- **Entrées** : les pistes du mélangeur (muet, volume) et les sources des scènes (lecture des réglages ; modification du texte, de la taille et de la couleur des sources Texte : c'est le « Now Playing » de BLAST).
- **Captures** : `SaveSourceScreenshot` (fichier) et `GetSourceScreenshot` (image en texte) pour une scène.
- **Statistiques** : `GetStats` avec CPU, RAM, temps de rendu et images répétées.
Ce que LENS ne sait pas faire (pause d'enregistrement, replay buffer) répond par une erreur claire au lieu de faire semblant.

### [APP-234] Chemin d'une capture demandée par Aura
**Fichier** : `crates/lens-app/src/aura.rs`
Un client distant choisit où écrire l'image : chemin absolu, dossier existant, extension `.png`, `.jpg` ou `.jpeg` qui correspond au format demandé, et jamais un fichier existant. Impossible donc d'écraser un fichier ou d'écrire autre chose qu'une image.

### [APP-235] Commandes Aura
**Fichier** : `crates/lens-app/src/aura.rs`
`aura_state`, `aura_save` (activé, port, réseau local), `aura_set_password` (8 caractères au moins), `aura_clear_password`, `aura_generate_password`. Changer le mot de passe redémarre le serveur : les clients connectés doivent se réidentifier.

### [APP-236] Aura dans l'interface
**Fichier** : `crates/lens-app/ui/app.js`
Paramètres › Aura : activation, port, réseau local, mot de passe (Générer, Enregistrer, Supprimer) et une ligne qui dit quoi régler dans BLAST. En haut de l'écran, la pastille donne l'état : arrêté, en attente, ou nombre de clients connectés (en vert).

### [APP-237] `Replay`
**Fichier** : `crates/lens-app/src/output.rs`
Le replay en cours : son encodage, son dossier temporaire (`lens-replay-<processus>`) et sa durée. Si FFmpeg s'arrête tout seul, le replay est arrêté et son dossier vidé, comme pour un enregistrement.

### [APP-238] Démarrer et arrêter le replay
**Fichier** : `crates/lens-app/src/output.rs`
`output_start_replay` prend les mêmes réglages que l'enregistrement et reçoit les images du moteur comme les autres sorties ; `output_stop_replay` l'arrête et efface ses morceaux. Les deux préviennent Aura (`ReplayBufferStateChanged`).

### [APP-239] `output_save_replay`
**Fichier** : `crates/lens-app/src/output.rs`
Enregistre les dernières secondes dans le dossier d'enregistrement (`LENS Replay <date> UTC.mkv`), renvoie le chemin, prévient l'interface et Aura (`ReplayBufferSaved`). `live_state` donne l'état réel des sorties (stream, enregistrement, replay) sans attendre la mesure de chaque seconde.

### [APP-240] Événements du replay
**Fichier** : `crates/lens-app/src/aura.rs`
`ReplayBufferStateChanged` et `ReplayBufferSaved`. Aura comprend aussi `GetReplayBufferStatus`, `StartReplayBuffer`, `StopReplayBuffer`, `ToggleReplayBuffer`, `SaveReplayBuffer` et `GetLastReplayBufferReplay`.

### [APP-241] Boutons du replay
**Fichier** : `crates/lens-app/ui/app.js`
**Replay** en haut à droite lance ou arrête le replay ; tant qu'il tourne, **Sauver le replay** apparaît et affiche le chemin du fichier une fois enregistré. La durée se règle dans Paramètres › Diffusion.

### [APP-242] Catalogue qui tient dans la fenêtre
**Fichier** : `crates/lens-app/ui/style.css`
Le panneau en verre du Catalogue prend la hauteur de la fenêtre, quelle qu'elle soit ; seule la grille des modules défile à l'intérieur. Avant, le panneau se tassait et les dernières tuiles débordaient en dessous quand la fenêtre était petite. Dans les Paramètres, les panneaux gardent leur hauteur et c'est la page qui défile. Le mélangeur défile aussi en hauteur quand il manque de place.

### [APP-243] Dépôt et version
**Fichier** : `crates/lens-app/src/update.rs`
`REPO` (où sont publiées les versions) et `CURRENT` (version compilée, prise dans `Cargo.toml`).

### [APP-244] `is_newer`
**Fichier** : `crates/lens-app/src/update.rs`
Compare deux versions avec la crate `semver` : `0.2.0` > `0.1.9`, une version finale > sa préversion (`0.1.0` > `0.1.0-rc.1`), un tag qui n'est pas une version n'est jamais « plus récent ».

### [APP-245] `installer`
**Fichier** : `crates/lens-app/src/update.rs`
Comment cette copie de LENS a été installée (installateur Windows, AppImage, .deb…), d'après Tauri. Sans installateur (compilée depuis les sources), la mise à jour automatique est désactivée.

### [APP-246] `check`
**Fichier** : `crates/lens-app/src/update.rs`
Demande la dernière version publiée à GitHub (10 s au plus). Les brouillons et préversions sont ignorés ; un dépôt sans version (ou privé) répond « aucune version ».

### [APP-247] Commandes d'information
**Fichier** : `crates/lens-app/src/update.rs`
`app_info` (version, type d'installation, réglages), `check_update` (une vérification automatique ne remonte rien si c'est à jour, ignoré ou injoignable), `save_updates`.

### [APP-248] `install_update`
**Fichier** : `crates/lens-app/src/update.rs`
Télécharge la mise à jour avec `tauri-plugin-updater`, qui **vérifie la signature** avec la clé publique de `tauri.conf.json`, installe puis relance LENS. Refusée pendant un stream, un enregistrement ou un replay (vérifié avant et après le téléchargement). La progression part vers l'interface (`lens://update-progress`).

### [APP-249] `open_link`
**Fichier** : `crates/lens-app/src/update.rs`
Ouvre une page du dépôt dans le navigateur ; tout autre lien est refusé.

### [APP-250] À propos et mises à jour
**Fichier** : `crates/lens-app/ui/app.js`
Panneau des Paramètres (version, vérification au démarrage, notes de version, installer, ignorer) et bandeau en haut de l'écran quand une nouvelle version est trouvée au démarrage.

### [APP-251] Style des mises à jour
**Fichier** : `crates/lens-app/ui/style.css`
Encadré de la nouvelle version (notes défilantes) et bandeau d'annonce.

### [APP-252] `Hotkeys`
**Fichier** : `crates/lens-app/src/hotkeys.rs`
État des raccourcis : la liste active et les erreurs d'enregistrement (combinaison déjà prise par une autre application, touche inconnue).

### [APP-253] `apply`
**Fichier** : `crates/lens-app/src/hotkeys.rs`
Désenregistre tout, puis enregistre chaque raccourci de la configuration auprès du système. Une combinaison refusée est notée dans les erreurs sans bloquer les autres.
```rust
for hk in &list { if let Err(e) = gs.register(hk.keys.as_str()) { errors.push(...) } }
```

### [APP-254] `on_shortcut`
**Fichier** : `crates/lens-app/src/hotkeys.rs`
Appelé par le greffon à chaque appui. Seul l'appui compte (pas le relâchement) ; l'action est lancée dans une tâche à part pour ne pas bloquer le système.

### [APP-255] `run`
**Fichier** : `crates/lens-app/src/hotkeys.rs`
Exécute l'action côté Rust, même si la fenêtre n'a pas le focus : scène (vers l'aperçu en mode studio, sinon directe), coupure d'une piste, stream, enregistrement, replay, sauvegarde du replay, transition, mode studio, aperçu, capture de la scène. Le résultat part dans l'évènement `lens://hotkey` pour une notification.

### [APP-256] `hotkeys_state` / `hotkeys_save`
**Fichier** : `crates/lens-app/src/hotkeys.rs`
Lecture et enregistrement des raccourcis depuis les Paramètres. La liste est nettoyée (`clean_hotkeys`), sauvée dans la configuration, puis réappliquée. `hotkeys_state` signale aussi une session Wayland, où les raccourcis globaux ne sont pas pris en charge.

### [APP-257] Panneau Raccourcis
**Fichier** : `crates/lens-app/ui/app.js`
Une ligne par raccourci : action (actions fixes, chaque scène, chaque piste du mélangeur), case « Touches » qui capte la combinaison appuyée, bouton Supprimer. Les listes de scènes et de pistes se mettent à jour quand elles changent.
```js
return [...mods, e.code].join("+");
```

### [APP-258] Style des raccourcis
**Fichier** : `crates/lens-app/ui/style.css`
Grille action / touches / suppression, en verre comme les autres panneaux.

### [APP-259] `output_pause_record`
**Fichier** : `crates/lens-app/src/output.rs`
Met l'enregistrement en pause ou le reprend (bouton Pause, raccourci `record-pause`, Aura). Le stream et le replay continuent. Prévient l'interface et les clients Aura seulement si l'état change.

### [APP-260] `aura::record_paused`
**Fichier** : `crates/lens-app/src/aura.rs`
Évènement `RecordStateChanged` avec `OBS_WEBSOCKET_OUTPUT_PAUSED` ou `OBS_WEBSOCKET_OUTPUT_RESUMED`, comme OBS. Les requêtes `PauseRecord`, `ResumeRecord` et `ToggleRecordPause` sont acceptées ; `GetRecordStatus` renvoie le vrai `outputPaused`.

### [APP-261] Bouton Pause
**Fichier** : `crates/lens-app/ui/app.js`
Visible pendant l'enregistrement, devient « Reprendre » en pause ; la pastille affiche « REC en pause ». Grisé (avec la raison en info-bulle) quand la pause n'est pas possible.

### [APP-262] `DrawingState`
**Fichier** : `crates/lens-app/src/drawing.rs`
Le dessin de la session (`[COR-68]`), partagé entre l'interface et le moteur.

### [APP-263] `change`
**Fichier** : `crates/lens-app/src/drawing.rs`
Toute modification passe par ici : refusée si le module Surface de dessin est déchargé ; prévient l'interface (`lens://drawing`) seulement si quelque chose a changé.

### [APP-264] `snapshot`
**Fichier** : `crates/lens-app/src/drawing.rs`
Lu par le moteur à chaque image : ne renvoie les tracés que si la version a changé depuis la dernière fois. Module déchargé : version 0, donc couche retirée.

### [APP-265] `drawing::sync`
**Fichier** : `crates/lens-app/src/drawing.rs`
Au déchargement du module, le dessin est effacé : un module déchargé ne garde rien. `clear_from_hotkey` efface le dessin depuis le raccourci `draw-clear`.

### [APP-266] Commandes du dessin
**Fichier** : `crates/lens-app/src/drawing.rs`
`drawing_state`, `drawing_add`, `drawing_undo`, `drawing_clear`, `drawing_erase`. La position de la gomme est vérifiée (nombres finis) avant d'arriver au cœur.

### [APP-267] Couche de dessin dans le moteur
**Fichier** : `crates/lens-app/src/program.rs`
Quand le dessin change, le moteur le redessine à la taille de sortie et l'envoie à la carte graphique ; sans tracé, la couche est retirée et ne coûte rien.
```rust
let layer = (!strokes.is_empty()).then(|| lens_render::render_drawing(settings.width, settings.height, &strokes));
let _ = comp.set_overlay(layer.as_ref());
```

### [APP-268] Surface de dessin (interface)
**Fichier** : `crates/lens-app/ui/drawing.js`
Barre d'outils sous le Programme : Déplacer (retour à l'édition des sources), Stylo, Surligneur, Ligne, Flèche, Rectangle, Texte, Gomme, couleur, épaisseur, Annuler, Tout effacer. Un calque transparent posé sur le Programme capte la souris seulement quand un outil de dessin est choisi.

### [APP-269] `drawSegments`
**Fichier** : `crates/lens-app/ui/drawing.js`
Même découpage que `[COR-65]`, pour afficher le trait pendant qu'on le trace, avant qu'il parte au moteur. Une fois lâché, c'est l'image du programme qui le montre ; si l'aperçu est coupé, l'interface dessine elle-même les tracés pour qu'on voie toujours ce qu'on fait.

### [APP-270] `drawSelect`
**Fichier** : `crates/lens-app/ui/drawing.js`
Change d'outil. Le texte s'écrit dans une petite case posée à l'endroit du clic (Entrée valide, Échap annule). La gomme efface pendant le glissé, au plus une demande toutes les 60 ms, plus une au lâcher.

### [APP-271] Style de la Surface de dessin
**Fichier** : `crates/lens-app/ui/style.css`
La barre passe à la ligne quand la fenêtre est étroite (une barre de défilement par-dessus les boutons empêchait de cliquer). Grisée quand le module est déchargé.

### [APP-272] Lecture différée dans le moteur
**Fichier** : `crates/lens-app/src/program.rs`
Le moteur active `set_pipelined`. Quand l'image NV12 n'est pas encore prête (toute première image), il n'envoie rien ce tour-ci et rattrape au suivant, au lieu de recalculer l'image sur le processeur.

### [APP-273] `audio_add_blast`
**Fichier** : `crates/lens-app/src/audio.rs`
Ajoute une tranche « BLAST (Aura) » qui reçoit le son antenne de BLAST par le canal audio Aura (`[AUD-74]`) : sur ce PC sans adresse, ou sur un autre poste avec son adresse et son port. La capture de l'application BLAST reste possible par « Une application… ».

### [APP-274] Choix « BLAST (Aura) »
**Fichier** : `crates/lens-app/ui/app.js`
Dans « Ajouter une entrée », groupe « Son du PC » : « BLAST (Aura) sur ce PC » (disparaît une fois la tranche ajoutée) et « BLAST sur un autre PC (Aura)… ». La tranche affiche sous son nom le titre en cours envoyé par BLAST.

### [APP-275] `emit_scope`
**Fichier** : `crates/lens-app/src/audio.rs`
Toutes les 66 ms, si un bus est regardé : spectre, points du goniomètre et corrélation, envoyés dans `lens://audio-scope`. Rien n'est calculé ni envoyé quand le Moniteur n'est pas affiché.

### [APP-276] `audio_scope`
**Fichier** : `crates/lens-app/src/audio.rs`
Choisit le bus analysé, ou arrête l'analyse (`null`). Refusé si le module Moniteur visuel est déchargé ; le décharger arrête l'analyse.

### [APP-277] Bloc Moniteur
**Fichier** : `crates/lens-app/ui/scope.js`
Bloc à droite des bus dans le mélangeur : choix du bus (B1 par défaut, le son du stream), spectre, goniomètre et barre de corrélation. L'analyse ne tourne que si le module est chargé, le bloc affiché et la fenêtre visible.

### [APP-278] Dessin du spectre et du goniomètre
**Fichier** : `crates/lens-app/ui/scope.js`
Barres du spectre qui retombent doucement (1,5 dB par image) pour rester lisibles ; repères 100 Hz, 1 kHz, 10 kHz. Goniomètre avec les axes L et R en diagonale ; le curseur de corrélation passe en rose sous 0.

### [APP-279] Style du Moniteur
**Fichier** : `crates/lens-app/ui/style.css`
Tailles réduites pour tenir à côté des bus sans faire défiler le mélangeur.

### [APP-280] Clés de dessin du chat et de la Gamebar
**Fichier** : `crates/lens-app/src/program.rs`
La clé d'une source chat ou Gamebar contient ses réglages et la valeur de `[RND-58]` ou `[RND-62]` : changer un réglage redessine tout de suite, une animation redessine au rythme voulu, et rien ne bouge sinon.

### [APP-281] Glow de la Gamebar dans le moteur
**Fichier** : `crates/lens-app/src/program.rs`
À chaque image, pour chaque Gamebar avec glow : lecture de la crête du bus choisi et passage dans son `GlowFollower`. Une Gamebar retirée de la scène perd son état.

### [APP-282] `audio::bus_peak`
**Fichier** : `crates/lens-app/src/audio.rs`
Crête d'un bus par son nom (A1, A2, B1, B2) ; 0 si le mélangeur ne tourne pas.

### [APP-283] `overlay_simulate`
**Fichier** : `crates/lens-app/src/overlay.rs`
Les boutons « Simuler un message » et « Simuler un événement » du site : ajoutent un message de test au chat ou un « Nouveau follower : LENS » aux événements, seulement dans LENS. Rien n'est envoyé sur la plateforme.

### [APP-284] Propriétés du chat et de la Gamebar
**Fichier** : `crates/lens-app/ui/scenes.js`
Les panneaux de réglage du site, dans les propriétés de la source : listes, couleurs, curseurs avec leur valeur, cases à cocher. Les champs du reflet et du glow n'apparaissent que s'ils servent.

### [APP-285] Style des propriétés
**Fichier** : `crates/lens-app/ui/style.css`
Cases à cocher sur deux colonnes, curseurs qui prennent la largeur disponible.

### [APP-286] `parse_rfc3339`
**Fichier** : `crates/lens-app/src/overlay.rs`
Lit l'heure de début du live donnée par Twitch (`2026-12-21T20:15:00Z`) en secondes depuis 1970, sans dépendance (calcul de jours de l'algorithme « days from civil »). La durée de la Gamebar vient de LENS quand il diffuse, sinon de Twitch : la durée reste juste après un redémarrage de LENS en plein live, ou si le stream part d'un autre logiciel.

### [APP-287] Input Display indisponible
**Fichier** : `crates/lens-app/src/program.rs`
L'Input Display affiche la raison quand il ne peut pas lire les touches : système non pris en charge, accès refusé, aucun périphérique (`[INP-17]`).

### [APP-288] Autorisation de capture retenue (Wayland)
**Fichier** : `crates/lens-app/src/portal.rs`
Le portail de capture donne un jeton à usage unique, un pour l'écran et un pour la fenêtre, gardé en mémoire tant que LENS tourne. À la réouverture d'une source, LENS le présente et le bureau peut ne pas redemander. Un refus efface le jeton.

### [APP-289] Risque d'écho
**Fichier** : `crates/lens-app/src/audio.rs`
Vrai pour la tranche « Son du PC » quand une tranche part en écoute A1, que l'écoute sort sur la sortie par défaut et que la capture n'exclut pas LENS : ce qu'on écoute repartirait dans le direct.

### [APP-290] Avertissement d'écho
**Fichier** : `crates/lens-app/ui/app.js`
Affiche « Risque d'écho » sous la tranche concernée, avec les deux solutions en infobulle : une autre sortie pour l'écoute, ou les outils PipeWire.

### [APP-291] Fenêtre « BLAST sur un autre PC »
**Fichier** : `crates/lens-app/ui/app.js`
Demande l'adresse et le port (4460) du poste BLAST, vérifie l'adresse, puis ajoute la tranche Aura. Rappelle que BLAST doit être en mode « Réseau local » et que le mot de passe Aura doit être le même des deux côtés.

### [APP-173] Édition dans le Programme
**Fichier** : `crates/lens-app/ui/scenes.js`
Calque transparent posé sur l'image du Programme. Les positions sont converties de l'écran vers le canevas logique 1920 × 1080 : la disposition est la même quelle que soit la taille de la fenêtre ou de la sortie. Un clic sélectionne la source la plus haute sous le curseur (la même que dans la liste Sources) ; clic sur le vide = aucune sélection.
```js
function toLogical(e) {
  const { r, k } = stageScale();
  return { x: (e.clientX - r.left) / k, y: (e.clientY - r.top) / k };
}
```

### [APP-174] Aimantation
**Fichier** : `crates/lens-app/ui/scenes.js`
En déplaçant, le bord gauche, le centre ou le bord droit de la source (et pareil en hauteur) se colle aux bords et au centre de l'écran à moins de 8 pixels écran ; une ligne bleue montre l'aimantation. Maintenir **Alt** pour la désactiver.

### [APP-175] Déplacer et redimensionner
**Fichier** : `crates/lens-app/ui/scenes.js`
Glisser la source la déplace ; les 8 poignées la redimensionnent. Les coins gardent les proportions (comme OBS), **Maj** les libère ; les poignées des côtés étirent dans un seul sens. Taille minimale 8 px. Pendant le geste, la transformation est envoyée au fil de l'eau (une requête à la fois, la dernière position n'est jamais perdue), le Programme suit en direct. Une source verrouillée affiche un cadre en pointillés et ne bouge pas. Flèches : 1 px, **Maj** + flèches : 10 px ; **Suppr** retire la source ; double-clic : Propriétés ; clic droit : le menu de la source.

### [APP-176] Cadre et guides
**Fichier** : `crates/lens-app/ui/scenes.js`
Cadre rouge autour de la source sélectionnée, et quatre guides vers les bords de l'écran avec la distance en pixels (gauche, droite, haut, bas), comme dans OBS. Un guide disparaît quand la source touche ou dépasse le bord.

### [APP-177] Ajouter une scène comme source
**Fichier** : `crates/lens-app/ui/scenes.js`
Menu « Ajouter une source › Scène » : liste les autres scènes. Une scène qui créerait une boucle est refusée avec un message.

### Sécurité de la fenêtre (`tauri.conf.json` et `capabilities/default.json`)
- **CSP stricte** : scripts et styles uniquement depuis l'application (`'self'`), aucun script en ligne, aucune ressource externe (pas de polices Google, pas de CDN, donc aucun appel réseau caché).
- **Permissions** : la fenêtre n'a que `core:default`. Pas d'accès au système de fichiers, au shell ni au réseau depuis l'interface ; tout passe par les commandes Rust listées dans `[APP-01]`.
