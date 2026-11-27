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

### Sécurité de la fenêtre (`tauri.conf.json` et `capabilities/default.json`)
- **CSP stricte** : scripts et styles uniquement depuis l'application (`'self'`), aucun script en ligne, aucune ressource externe (pas de polices Google, pas de CDN, donc aucun appel réseau caché).
- **Permissions** : la fenêtre n'a que `core:default`. Pas d'accès au système de fichiers, au shell ni au réseau depuis l'interface ; tout passe par les commandes Rust listées dans `[APP-01]`.
