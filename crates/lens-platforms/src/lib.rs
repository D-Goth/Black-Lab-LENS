use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;

mod events;
mod keyring_store;
mod tokens;
pub mod twitch;

pub use events::{ConnectionStatus, PlatformEvent, sanitize_color};
pub use keyring_store::KeyringStore;
pub use tokens::{TokenSet, now_secs};

// [PLT-01]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Twitch,
    YouTube,
    Kick,
}

impl Platform {
    pub const ALL: [Platform; 3] = [Platform::Twitch, Platform::YouTube, Platform::Kick];

    pub fn label(self) -> &'static str {
        match self {
            Platform::Twitch => "Twitch",
            Platform::YouTube => "YouTube",
            Platform::Kick => "Kick",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Platform::Twitch => "twitch",
            Platform::YouTube => "youtube",
            Platform::Kick => "kick",
        }
    }
}

// [PLT-02]
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}

// [PLT-03]
#[derive(Debug, thiserror::Error)]
pub enum CredentialError {
    #[error("trousseau du système indisponible : {0}")]
    Unavailable(String),
    #[error("accès au trousseau refusé")]
    Denied,
    #[error("contenu du trousseau illisible pour {0}")]
    Corrupted(&'static str),
}

// [PLT-04]
pub trait CredentialStore: Send + Sync {
    fn get(&self, platform: Platform) -> Result<Option<Secret>, CredentialError>;
    fn set(&mut self, platform: Platform, secret: Secret) -> Result<(), CredentialError>;
    fn delete(&mut self, platform: Platform) -> Result<(), CredentialError>;
}

// [PLT-05]
#[derive(Debug, Default)]
pub struct MemoryStore {
    secrets: BTreeMap<Platform, Secret>,
}

impl CredentialStore for MemoryStore {
    fn get(&self, platform: Platform) -> Result<Option<Secret>, CredentialError> {
        Ok(self.secrets.get(&platform).cloned())
    }

    fn set(&mut self, platform: Platform, secret: Secret) -> Result<(), CredentialError> {
        self.secrets.insert(platform, secret);
        Ok(())
    }

    fn delete(&mut self, platform: Platform) -> Result<(), CredentialError> {
        self.secrets.remove(&platform);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_secret_n_apparait_jamais_dans_les_journaux() {
        let s = Secret::new("oauth:abcdef123456");
        assert_eq!(format!("{s:?}"), "Secret(***)");
        assert_eq!(s.expose(), "oauth:abcdef123456");
    }

    #[test]
    fn le_coffre_memoire_stocke_et_supprime() {
        let mut store = MemoryStore::default();
        store.set(Platform::Kick, Secret::new("jeton")).unwrap();
        assert_eq!(
            store.get(Platform::Kick).unwrap(),
            Some(Secret::new("jeton"))
        );
        store.delete(Platform::Kick).unwrap();
        assert_eq!(store.get(Platform::Kick).unwrap(), None);
    }
}
