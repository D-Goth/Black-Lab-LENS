use semver::Version;

use crate::Capability;

// [MDL-05]
#[derive(Debug, thiserror::Error)]
pub enum ModuleError {
    #[error("module inconnu : {0}")]
    Unknown(String),
    #[error("module déjà enregistré : {0}")]
    Duplicate(String),
    #[error("capacité {capability:?} refusée pour le module {module}")]
    CapabilityDenied {
        module: String,
        capability: Capability,
    },
    #[error("échec du chargement de {module} : {reason}")]
    LoadFailed { module: String, reason: String },
    #[error("échec du déchargement de {module} : {reason}")]
    UnloadFailed { module: String, reason: String },
    #[error("réglages invalides pour {module} : {reason}")]
    InvalidSettings { module: String, reason: String },
    #[error("la version {new} n'est pas plus récente que {current}")]
    NotNewer { current: Version, new: Version },
    #[error("mise à jour annulée, ancienne version restaurée : {0}")]
    RolledBack(Box<ModuleError>),
}
