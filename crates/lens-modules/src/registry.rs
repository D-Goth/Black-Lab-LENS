use std::collections::{BTreeMap, BTreeSet};

use crate::{Capability, Manifest, Module, ModuleContext, ModuleError};

// [MDL-08]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleState {
    Unloaded,
    Loaded,
}

struct Entry {
    module: Box<dyn Module>,
    state: ModuleState,
    settings: serde_json::Value,
}

// [MDL-09]
pub struct Registry {
    entries: BTreeMap<String, Entry>,
    allowed: BTreeSet<Capability>,
}

impl Registry {
    pub fn new(allowed: impl IntoIterator<Item = Capability>) -> Self {
        Self {
            entries: BTreeMap::new(),
            allowed: allowed.into_iter().collect(),
        }
    }

    // [MDL-10]
    pub fn register(
        &mut self,
        module: Box<dyn Module>,
        settings: serde_json::Value,
    ) -> Result<(), ModuleError> {
        let id = module.manifest().id.to_owned();
        if self.entries.contains_key(&id) {
            return Err(ModuleError::Duplicate(id));
        }
        self.entries.insert(
            id,
            Entry {
                module,
                state: ModuleState::Unloaded,
                settings,
            },
        );
        Ok(())
    }

    // [MDL-11]
    pub fn load(&mut self, id: &str) -> Result<(), ModuleError> {
        let allowed = &self.allowed;
        let entry = self
            .entries
            .get_mut(id)
            .ok_or_else(|| ModuleError::Unknown(id.to_owned()))?;
        if entry.state == ModuleState::Loaded {
            return Ok(());
        }
        activate(entry, allowed)
    }

    // [MDL-12]
    pub fn unload(&mut self, id: &str) -> Result<(), ModuleError> {
        let entry = self.entry_mut(id)?;
        if entry.state == ModuleState::Unloaded {
            return Ok(());
        }
        entry.module.unload()?;
        entry.state = ModuleState::Unloaded;
        Ok(())
    }

    // [MDL-13]
    pub fn set_loaded(&mut self, id: &str, loaded: bool) -> Result<(), ModuleError> {
        if loaded {
            self.load(id)
        } else {
            self.unload(id)
        }
    }

    // [MDL-14]
    pub fn update_settings(
        &mut self,
        id: &str,
        settings: serde_json::Value,
    ) -> Result<(), ModuleError> {
        let entry = self.entry_mut(id)?;
        if entry.state == ModuleState::Loaded {
            entry.module.apply_settings(&settings)?;
        }
        entry.settings = settings;
        Ok(())
    }

    // [MDL-15]
    pub fn replace(&mut self, new_module: Box<dyn Module>) -> Result<(), ModuleError> {
        let id = new_module.manifest().id.to_owned();
        let new_version = new_module.manifest().version.clone();
        let allowed = &self.allowed;
        let entry = self
            .entries
            .get_mut(&id)
            .ok_or_else(|| ModuleError::Unknown(id.clone()))?;

        let current = entry.module.manifest().version.clone();
        if new_version <= current {
            return Err(ModuleError::NotNewer {
                current,
                new: new_version,
            });
        }

        let was_loaded = entry.state == ModuleState::Loaded;
        if was_loaded {
            entry.module.unload()?;
            entry.state = ModuleState::Unloaded;
        }

        let previous = std::mem::replace(&mut entry.module, new_module);
        if !was_loaded {
            return Ok(());
        }

        match activate(entry, allowed) {
            Ok(()) => Ok(()),
            Err(err) => {
                entry.module = previous;
                activate(entry, allowed)?;
                Err(ModuleError::RolledBack(Box::new(err)))
            }
        }
    }

    pub fn state(&self, id: &str) -> Option<ModuleState> {
        self.entries.get(id).map(|e| e.state)
    }

    pub fn manifest(&self, id: &str) -> Option<&Manifest> {
        self.entries.get(id).map(|e| e.module.manifest())
    }

    pub fn loaded_count(&self) -> usize {
        self.entries
            .values()
            .filter(|e| e.state == ModuleState::Loaded)
            .count()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn entry_mut(&mut self, id: &str) -> Result<&mut Entry, ModuleError> {
        self.entries
            .get_mut(id)
            .ok_or_else(|| ModuleError::Unknown(id.to_owned()))
    }
}

// [MDL-16]
fn activate(entry: &mut Entry, allowed: &BTreeSet<Capability>) -> Result<(), ModuleError> {
    let id = entry.module.manifest().id;
    let needs = entry.module.manifest().needs;
    if let Some(denied) = needs.iter().find(|c| !allowed.contains(c)) {
        return Err(ModuleError::CapabilityDenied {
            module: id.to_owned(),
            capability: *denied,
        });
    }
    let ctx = ModuleContext::new(id, needs.iter().copied());
    entry.module.load(&ctx)?;
    if let Err(err) = entry.module.apply_settings(&entry.settings) {
        let _ = entry.module.unload();
        return Err(err);
    }
    entry.state = ModuleState::Loaded;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use semver::Version;

    use super::*;
    use crate::Category;

    #[derive(Default)]
    struct Journal(Mutex<Vec<String>>);

    impl Journal {
        fn push(&self, line: String) {
            self.0.lock().unwrap().push(line);
        }
        fn lines(&self) -> Vec<String> {
            self.0.lock().unwrap().clone()
        }
    }

    struct Fake {
        manifest: Manifest,
        fail_load: bool,
        journal: Arc<Journal>,
    }

    impl Fake {
        fn boxed(
            version: &str,
            needs: &'static [Capability],
            fail_load: bool,
            journal: &Arc<Journal>,
        ) -> Box<dyn Module> {
            Box::new(Self {
                manifest: Manifest {
                    id: "gamebar",
                    name: "Gamebar",
                    version: Version::parse(version).unwrap(),
                    category: Category::Display,
                    needs,
                },
                fail_load,
                journal: Arc::clone(journal),
            })
        }
    }

    impl Module for Fake {
        fn manifest(&self) -> &Manifest {
            &self.manifest
        }
        fn load(&mut self, ctx: &ModuleContext) -> Result<(), ModuleError> {
            ctx.require(Capability::PlatformStats)?;
            if self.fail_load {
                return Err(ModuleError::LoadFailed {
                    module: self.manifest.id.to_owned(),
                    reason: "panne simulée".to_owned(),
                });
            }
            self.journal.push(format!("load {}", self.manifest.version));
            Ok(())
        }
        fn unload(&mut self) -> Result<(), ModuleError> {
            self.journal
                .push(format!("unload {}", self.manifest.version));
            Ok(())
        }
        fn apply_settings(&mut self, settings: &serde_json::Value) -> Result<(), ModuleError> {
            self.journal.push(format!("settings {settings}"));
            Ok(())
        }
    }

    const STATS: &[Capability] = &[Capability::PlatformStats];

    fn registry_with(version: &str, journal: &Arc<Journal>) -> Registry {
        let mut r = Registry::new(Capability::ALL);
        r.register(
            Fake::boxed(version, STATS, false, journal),
            serde_json::json!({"orientation": "verticale"}),
        )
        .unwrap();
        r
    }

    #[test]
    fn un_module_enregistre_reste_decharge() {
        let j = Arc::new(Journal::default());
        let r = registry_with("0.1.0", &j);
        assert_eq!(r.state("gamebar"), Some(ModuleState::Unloaded));
        assert!(j.lines().is_empty());
    }

    #[test]
    fn la_case_charge_puis_decharge() {
        let j = Arc::new(Journal::default());
        let mut r = registry_with("0.1.0", &j);
        r.set_loaded("gamebar", true).unwrap();
        assert_eq!(r.loaded_count(), 1);
        r.set_loaded("gamebar", false).unwrap();
        assert_eq!(r.loaded_count(), 0);
        assert_eq!(j.lines()[0], "load 0.1.0");
        assert_eq!(j.lines().last().unwrap(), "unload 0.1.0");
    }

    #[test]
    fn une_capacite_non_autorisee_bloque_le_chargement() {
        let j = Arc::new(Journal::default());
        let mut r = Registry::new([Capability::Gpu]);
        r.register(
            Fake::boxed("0.1.0", STATS, false, &j),
            serde_json::Value::Null,
        )
        .unwrap();
        let err = r.load("gamebar").unwrap_err();
        assert!(matches!(
            err,
            ModuleError::CapabilityDenied {
                capability: Capability::PlatformStats,
                ..
            }
        ));
        assert_eq!(r.state("gamebar"), Some(ModuleState::Unloaded));
    }

    #[test]
    fn un_module_sans_la_capacite_dans_son_manifeste_ne_l_obtient_pas() {
        let j = Arc::new(Journal::default());
        let mut r = Registry::new(Capability::ALL);
        r.register(
            Fake::boxed("0.1.0", &[], false, &j),
            serde_json::Value::Null,
        )
        .unwrap();
        assert!(r.load("gamebar").is_err());
    }

    #[test]
    fn la_mise_a_jour_garde_les_reglages_et_recharge() {
        let j = Arc::new(Journal::default());
        let mut r = registry_with("0.1.0", &j);
        r.load("gamebar").unwrap();
        r.replace(Fake::boxed("0.2.0", STATS, false, &j)).unwrap();
        assert_eq!(
            r.manifest("gamebar").unwrap().version,
            Version::new(0, 2, 0)
        );
        assert_eq!(r.state("gamebar"), Some(ModuleState::Loaded));
        assert!(j.lines().contains(&"load 0.2.0".to_owned()));
        assert_eq!(
            j.lines().last().unwrap(),
            r#"settings {"orientation":"verticale"}"#
        );
    }

    #[test]
    fn une_mise_a_jour_qui_echoue_restaure_l_ancienne_version() {
        let j = Arc::new(Journal::default());
        let mut r = registry_with("0.1.0", &j);
        r.load("gamebar").unwrap();
        let err = r
            .replace(Fake::boxed("0.2.0", STATS, true, &j))
            .unwrap_err();
        assert!(matches!(err, ModuleError::RolledBack(_)));
        assert_eq!(
            r.manifest("gamebar").unwrap().version,
            Version::new(0, 1, 0)
        );
        assert_eq!(r.state("gamebar"), Some(ModuleState::Loaded));
    }

    #[test]
    fn une_version_plus_ancienne_est_refusee() {
        let j = Arc::new(Journal::default());
        let mut r = registry_with("0.2.0", &j);
        let err = r
            .replace(Fake::boxed("0.1.0", STATS, false, &j))
            .unwrap_err();
        assert!(matches!(err, ModuleError::NotNewer { .. }));
    }

    #[test]
    fn un_module_decharge_mis_a_jour_reste_decharge() {
        let j = Arc::new(Journal::default());
        let mut r = registry_with("0.1.0", &j);
        r.replace(Fake::boxed("0.2.0", STATS, false, &j)).unwrap();
        assert_eq!(r.state("gamebar"), Some(ModuleState::Unloaded));
        assert!(j.lines().is_empty());
    }

    #[test]
    fn un_doublon_est_refuse() {
        let j = Arc::new(Journal::default());
        let mut r = registry_with("0.1.0", &j);
        let err = r
            .register(
                Fake::boxed("0.1.0", STATS, false, &j),
                serde_json::Value::Null,
            )
            .unwrap_err();
        assert!(matches!(err, ModuleError::Duplicate(_)));
    }
}
