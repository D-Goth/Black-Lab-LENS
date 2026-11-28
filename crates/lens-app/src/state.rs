use std::fs;
use std::path::{Path, PathBuf};

use lens_core::{UserConfig, is_valid_client_id};
use lens_modules::{Capability, ModuleState, Registry};
use serde::Serialize;

use crate::catalog::{BuiltinModule, CATALOG, CatalogEntry, category_label};

// [APP-06]
pub struct AppState {
    config: UserConfig,
    registry: Registry,
    config_path: Option<PathBuf>,
    read_only: bool,
}

// [APP-07]
#[derive(Debug, Serialize)]
pub struct StateView {
    pub version: &'static str,
    pub glass: bool,
    pub accent: String,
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
    fn un_module_inconnu_est_refuse() {
        let mut state = AppState::init(None);
        assert!(state.set_module_loaded("<script>", true).is_err());
    }
}
