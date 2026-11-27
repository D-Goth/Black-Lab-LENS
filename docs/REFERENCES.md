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
Apparence : glassmorphisme (activé par défaut, désactivable), couleur d'accent, fond d'écran.
```rust
pub struct Appearance {
    pub glass: bool,
    pub accent: String,
    pub wallpaper: String,
}
```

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

---

## lens-modules (`MDL`)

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

---

## lens-app (`APP`)

### [APP-01] Point d'entrée
**Fichier** : `crates/lens-app/src/main.rs`
Démarrage provisoire en console : crée la configuration par défaut et le catalogue, affiche l'état. Sera remplacé par le lancement de l'application Tauri.
```rust
fn main() -> anyhow::Result<()> {
    let config = UserConfig::default();
    let registry = Registry::new(Capability::ALL);
```
