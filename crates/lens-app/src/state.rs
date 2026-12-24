use std::fs;
use std::path::{Path, PathBuf};

use lens_audio::{ChannelRole, ChannelStrip};
use lens_core::{
    MonitorConfig, OutputConfig, SceneCollection, SceneOp, StripConfig, UserConfig,
    is_valid_client_id,
};
use lens_modules::{Capability, ModuleState, Registry};
use serde::Serialize;

use crate::catalog::{BuiltinModule, CATALOG, CatalogEntry, category_label};

pub const DEFAULT_INPUT: &str = "defaut";
const MAX_DEVICE_NAME: usize = 160;
const MAX_EXTRA_INPUTS: usize = 7;

// [APP-06]
pub struct AppState {
    config: UserConfig,
    registry: Registry,
    config_path: Option<PathBuf>,
    read_only: bool,
}

const MAX_WALLPAPER_BYTES: u64 = 40 * 1024 * 1024;

// [APP-07]
#[derive(Debug, Serialize)]
pub struct StateView {
    pub version: &'static str,
    pub glass: bool,
    pub accent: String,
    pub appearance: lens_core::Appearance,
    pub wallpaper_path: Option<String>,
    pub read_only: bool,
    pub loaded_count: usize,
    pub total: usize,
    pub modules: Vec<ModuleView>,
}

#[derive(Debug, Serialize)]
pub struct ModuleView {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub author: &'static str,
    pub description: &'static str,
    pub version: String,
    pub loaded: bool,
}

impl AppState {
    // [APP-08]
    pub fn init(config_path: Option<PathBuf>) -> Self {
        let (config, read_only) = match config_path.as_deref().map(read_config) {
            Some(Ok(Some(config))) => (config, false),
            Some(Ok(None)) | None => (UserConfig::default(), false),
            Some(Err(err)) => {
                eprintln!("[APP-08] {err}");
                (UserConfig::default(), true)
            }
        };

        let mut state = Self {
            config,
            registry: Registry::new(Capability::ALL),
            config_path,
            read_only,
        };

        for entry in CATALOG {
            state.register_builtin(entry);
        }
        state
    }

    fn register_builtin(&mut self, entry: &CatalogEntry) {
        let saved = self.config.modules.get(entry.id).cloned();
        let settings = saved
            .as_ref()
            .map(|m| m.settings.clone())
            .unwrap_or(serde_json::Value::Null);
        let loaded = saved.map(|m| m.loaded).unwrap_or(entry.default_loaded);

        if let Err(err) = self
            .registry
            .register(Box::new(BuiltinModule::from_entry(entry)), settings)
        {
            eprintln!("[APP-08] {err}");
            return;
        }
        if loaded && let Err(err) = self.registry.load(entry.id) {
            eprintln!("[APP-08] {err}");
        }
    }

    // [APP-09]
    pub fn set_module_loaded(&mut self, id: &str, loaded: bool) -> Result<(), String> {
        self.registry
            .set_loaded(id, loaded)
            .map_err(|e| e.to_string())?;
        self.config.modules.entry(id.to_owned()).or_default().loaded = loaded;
        self.save()
    }

    // [APP-10]
    pub fn set_glass(&mut self, enabled: bool) -> Result<(), String> {
        self.config.appearance.glass = enabled;
        self.save()
    }

    // [APP-206]
    pub fn set_appearance(&mut self, next: lens_core::Appearance) -> Result<(), String> {
        let current = &self.config.appearance;
        self.config.appearance = lens_core::Appearance {
            accent: current.accent.clone(),
            wallpaper_image: current.wallpaper_image.clone(),
            ..next
        }
        .clamped();
        self.save()
    }

    pub fn config_dir(&self) -> Option<PathBuf> {
        self.config_path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
    }

    fn wallpaper_path(&self) -> Option<String> {
        let name = self.config.appearance.wallpaper_image.as_deref()?;
        let path = self.config_dir()?.join(name);
        path.is_file().then(|| path.display().to_string())
    }

    // [APP-207]
    pub fn set_wallpaper_image(&mut self, source: &Path) -> Result<(), String> {
        let ext = source
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .filter(|e| lens_core::WALLPAPER_EXTENSIONS.contains(&e.as_str()))
            .ok_or("format d'image non pris en charge (JPEG, PNG, WebP ou AVIF)")?;
        let size = fs::metadata(source).map_err(|e| e.to_string())?.len();
        if size > MAX_WALLPAPER_BYTES {
            return Err("image trop lourde (40 Mo au maximum)".to_owned());
        }
        let dir = self
            .config_dir()
            .ok_or("dossier de configuration indisponible")?;
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default();
        let name = format!("background-{stamp}.{ext}");
        fs::copy(source, dir.join(&name)).map_err(|e| format!("copie impossible : {e}"))?;
        self.config.appearance.wallpaper_image = Some(name.clone());
        self.config.appearance.wallpaper = "image".to_owned();
        self.config.appearance.glass = true;
        self.remove_wallpapers(Some(&name));
        self.save()
    }

    pub fn clear_wallpaper_image(&mut self) -> Result<(), String> {
        self.config.appearance.wallpaper_image = None;
        if self.config.appearance.wallpaper == "image" {
            self.config.appearance.wallpaper = lens_core::WALLPAPERS[0].to_owned();
        }
        self.remove_wallpapers(None);
        self.save()
    }

    fn remove_wallpapers(&self, keep: Option<&str>) {
        let Some(Ok(dir)) = self.config_dir().map(fs::read_dir) else {
            return;
        };
        for entry in dir.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if lens_core::is_wallpaper_file(&name) && Some(name.as_str()) != keep {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    // [APP-26]
    pub fn set_twitch_client_id(&mut self, client_id: &str) -> Result<(), String> {
        let client_id = client_id.trim();
        if !client_id.is_empty() && !is_valid_client_id(client_id) {
            return Err("Client ID invalide : 20 à 64 lettres ou chiffres".to_owned());
        }
        self.config.platforms.twitch.client_id = client_id.to_owned();
        self.save()
    }

    pub fn twitch_client_id(&self) -> Option<String> {
        let id = &self.config.platforms.twitch.client_id;
        is_valid_client_id(id).then(|| id.clone())
    }

    // [APP-27]
    pub fn is_loaded(&self, id: &str) -> bool {
        self.registry.state(id) == Some(ModuleState::Loaded)
    }

    // [APP-46]
    pub fn audio_inputs(&self) -> Vec<String> {
        std::iter::once(DEFAULT_INPUT.to_owned())
            .chain(self.config.audio.inputs.iter().cloned())
            .collect()
    }

    // [APP-47]
    pub fn audio_strip(&self, id: &str) -> ChannelStrip {
        let saved = self
            .config
            .audio
            .strips
            .get(id)
            .cloned()
            .unwrap_or_default();
        let role = match lens_audio::SystemSource::parse(id) {
            Some(lens_audio::SystemSource::Desktop) => ChannelRole::Desktop,
            Some(lens_audio::SystemSource::App(_) | lens_audio::SystemSource::Aura { .. }) => {
                ChannelRole::Application
            }
            None => ChannelRole::input_role(&saved.role).unwrap_or(ChannelRole::Microphone),
        };
        ChannelStrip::new(id, role).restore(saved.fader, saved.muted, saved.buses)
    }

    // [APP-48]
    pub fn update_strip(
        &mut self,
        id: &str,
        change: impl FnOnce(&mut ChannelStrip) -> Result<(), String>,
    ) -> Result<(), String> {
        if !self.audio_inputs().iter().any(|i| i == id) {
            return Err("entrée audio inconnue".to_owned());
        }
        let mut strip = self.audio_strip(id);
        change(&mut strip)?;
        self.config.audio.strips.insert(
            id.to_owned(),
            StripConfig {
                fader: strip.fader,
                muted: strip.muted,
                buses: strip.buses().bits(),
                role: strip.role.key().to_owned(),
            },
        );
        self.save()
    }

    // [APP-49]
    pub fn add_audio_input(&mut self, name: &str) -> Result<(), String> {
        if name.is_empty() || name.len() > MAX_DEVICE_NAME || name == DEFAULT_INPUT {
            return Err("nom de périphérique invalide".to_owned());
        }
        if self.config.audio.inputs.iter().any(|i| i == name) {
            return Ok(());
        }
        if self.config.audio.inputs.len() >= MAX_EXTRA_INPUTS {
            return Err(format!(
                "{MAX_EXTRA_INPUTS} entrées supplémentaires au maximum"
            ));
        }
        self.config.audio.inputs.push(name.to_owned());
        self.save()
    }

    pub fn remove_audio_input(&mut self, id: &str) -> Result<(), String> {
        self.config.audio.inputs.retain(|i| i != id);
        self.config.audio.strips.remove(id);
        self.save()
    }

    // [APP-117]
    pub fn monitor_config(&self) -> MonitorConfig {
        self.config.audio.monitor.clone()
    }

    pub fn set_monitor_config(&mut self, monitor: MonitorConfig) -> Result<(), String> {
        if monitor.device.len() > MAX_DEVICE_NAME {
            return Err("nom de périphérique invalide".to_owned());
        }
        self.config.audio.monitor = monitor;
        self.save()
    }

    // [APP-130]
    pub fn scenes(&self) -> SceneCollection {
        self.config.scenes.clone().normalized()
    }

    pub fn apply_scene_op(&mut self, op: SceneOp) -> Result<SceneCollection, String> {
        let mut scenes = self.scenes();
        scenes.apply(op).map_err(|e| e.to_string())?;
        self.config.scenes = scenes.clone();
        self.save()?;
        Ok(scenes)
    }

    // [APP-65]
    pub fn hotkeys(&self) -> Vec<lens_core::Hotkey> {
        self.config.hotkeys.clone()
    }

    pub fn set_hotkeys(&mut self, hotkeys: Vec<lens_core::Hotkey>) -> Result<(), String> {
        self.config.hotkeys = hotkeys;
        self.save()
    }

    pub fn updates_config(&self) -> lens_core::UpdatesConfig {
        self.config.updates.clone()
    }

    pub fn set_updates_config(&mut self, updates: lens_core::UpdatesConfig) -> Result<(), String> {
        self.config.updates = updates;
        self.save()
    }

    pub fn aura_config(&self) -> lens_core::AuraConfig {
        self.config.aura
    }

    pub fn set_aura_config(&mut self, aura: lens_core::AuraConfig) -> Result<(), String> {
        self.config.aura = aura.normalized();
        self.save()
    }

    pub fn output_config(&self) -> OutputConfig {
        self.config.output.clone().normalized()
    }

    // [APP-66]
    pub fn set_output_config(&mut self, output: OutputConfig) -> Result<(), String> {
        let output = output.normalized();
        crate::output::validate_config(&output)?;
        self.config.output = output;
        self.save()
    }

    // [APP-11]
    fn save(&self) -> Result<(), String> {
        if self.read_only {
            return Ok(());
        }
        let Some(path) = &self.config_path else {
            return Ok(());
        };
        write_config(path, &self.config).map_err(|e| format!("sauvegarde impossible : {e}"))
    }

    // [APP-12]
    pub fn view(&self) -> StateView {
        let modules: Vec<ModuleView> = CATALOG
            .iter()
            .map(|entry| ModuleView {
                id: entry.id,
                name: entry.name,
                category: category_label(entry.category),
                author: entry.author,
                description: entry.description,
                version: self
                    .registry
                    .manifest(entry.id)
                    .map(|m| m.version.to_string())
                    .unwrap_or_default(),
                loaded: self.registry.state(entry.id) == Some(ModuleState::Loaded),
            })
            .collect();

        StateView {
            version: env!("CARGO_PKG_VERSION"),
            glass: self.config.appearance.glass,
            accent: self.config.appearance.accent.clone(),
            appearance: self.config.appearance.clone(),
            wallpaper_path: self.wallpaper_path(),
            read_only: self.read_only,
            loaded_count: self.registry.loaded_count(),
            total: self.registry.len(),
            modules,
        }
    }
}

// [APP-13]
fn read_config(path: &Path) -> Result<Option<UserConfig>, String> {
    match fs::read_to_string(path) {
        Ok(raw) => UserConfig::from_json(&raw)
            .map(Some)
            .map_err(|e| format!("{e} — fichier laissé intact : {}", path.display())),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(format!("lecture impossible de {} : {err}", path.display())),
    }
}

// [APP-14]
fn write_config(path: &Path, config: &UserConfig) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let json = config
        .to_json()
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lens-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("config.json")
    }

    #[test]
    fn premier_lancement_charge_les_modules_par_defaut() {
        let state = AppState::init(None);
        let view = state.view();
        let defaults = CATALOG.iter().filter(|e| e.default_loaded).count();
        assert_eq!(view.loaded_count, defaults);
        assert_eq!(view.total, CATALOG.len());
    }

    #[test]
    fn l_etat_des_cases_survit_au_redemarrage() {
        let path = temp_path("cases");
        let mut state = AppState::init(Some(path.clone()));
        state.set_module_loaded("gamebar", false).unwrap();
        state.set_module_loaded("ndi", true).unwrap();
        state.set_glass(false).unwrap();

        let relu = AppState::init(Some(path)).view();
        let gamebar = relu.modules.iter().find(|m| m.id == "gamebar").unwrap();
        let ndi = relu.modules.iter().find(|m| m.id == "ndi").unwrap();
        assert!(!gamebar.loaded);
        assert!(ndi.loaded);
        assert!(!relu.glass);
    }

    #[test]
    fn une_configuration_trop_recente_n_est_jamais_ecrasee() {
        let path = temp_path("recente");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let original = r#"{ "version": 99 }"#;
        fs::write(&path, original).unwrap();

        let mut state = AppState::init(Some(path.clone()));
        assert!(state.view().read_only);
        state.set_glass(false).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }

    #[test]
    fn client_id_twitch_valide_et_memorise() {
        let path = temp_path("clientid");
        let mut state = AppState::init(Some(path.clone()));
        assert!(state.set_twitch_client_id("pas valide !").is_err());
        state
            .set_twitch_client_id("abcdefghij0123456789abcdefghij")
            .unwrap();
        let relu = AppState::init(Some(path));
        assert_eq!(
            relu.twitch_client_id().as_deref(),
            Some("abcdefghij0123456789abcdefghij")
        );
    }

    #[test]
    fn le_micro_ne_peut_pas_etre_route_vers_le_casque() {
        let mut state = AppState::init(None);
        let err = state.update_strip(DEFAULT_INPUT, |s| {
            s.set_route(lens_audio::Bus::A1, true)
                .map_err(|e| e.to_string())
        });
        assert!(err.is_err());
        assert!(
            !state
                .audio_strip(DEFAULT_INPUT)
                .buses()
                .contains(lens_audio::Bus::A1)
        );
    }

    #[test]
    fn reglages_d_une_tranche_memorises() {
        let path = temp_path("audio");
        let mut state = AppState::init(Some(path.clone()));
        state
            .update_strip(DEFAULT_INPUT, |s| {
                s.fader = 50;
                s.muted = true;
                Ok(())
            })
            .unwrap();
        let relu = AppState::init(Some(path));
        let strip = relu.audio_strip(DEFAULT_INPUT);
        assert_eq!(strip.fader, 50);
        assert!(strip.muted);
    }

    #[test]
    fn une_entree_inconnue_est_refusee() {
        let mut state = AppState::init(None);
        assert!(state.update_strip("pirate", |_| Ok(())).is_err());
    }

    #[test]
    fn un_module_inconnu_est_refuse() {
        let mut state = AppState::init(None);
        assert!(state.set_module_loaded("<script>", true).is_err());
    }
}
