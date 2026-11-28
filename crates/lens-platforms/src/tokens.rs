use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::Secret;

// [PLT-06]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenSet {
    pub access: Secret,
    pub refresh: Option<Secret>,
    pub expires_at: u64,
    pub scopes: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    access: String,
    refresh: Option<String>,
    expires_at: u64,
    scopes: Vec<String>,
}

impl TokenSet {
    // [PLT-07]
    pub fn to_secret(&self) -> Result<Secret, serde_json::Error> {
        let stored = Stored {
            access: self.access.expose().to_owned(),
            refresh: self.refresh.as_ref().map(|s| s.expose().to_owned()),
            expires_at: self.expires_at,
            scopes: self.scopes.clone(),
        };
        serde_json::to_string(&stored).map(Secret::new)
    }

    pub fn from_secret(secret: &Secret) -> Result<Self, serde_json::Error> {
        let stored: Stored = serde_json::from_str(secret.expose())?;
        Ok(Self {
            access: Secret::new(stored.access),
            refresh: stored.refresh.map(Secret::new),
            expires_at: stored.expires_at,
            scopes: stored.scopes,
        })
    }

    // [PLT-08]
    pub fn expires_within(&self, now: u64, margin_secs: u64) -> bool {
        now.saturating_add(margin_secs) >= self.expires_at
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> TokenSet {
        TokenSet {
            access: Secret::new("acces"),
            refresh: Some(Secret::new("rafraichissement")),
            expires_at: 1_000,
            scopes: vec!["user:read:chat".to_owned()],
        }
    }

    #[test]
    fn aller_retour_vers_le_trousseau() {
        let t = sample();
        assert_eq!(TokenSet::from_secret(&t.to_secret().unwrap()).unwrap(), t);
    }

    #[test]
    fn expiration_avec_marge() {
        let t = sample();
        assert!(!t.expires_within(500, 300));
        assert!(t.expires_within(800, 300));
    }

    #[test]
    fn le_debug_ne_revele_aucun_jeton() {
        let dump = format!("{:?}", sample());
        assert!(!dump.contains("acces\""));
        assert!(!dump.contains("rafraichissement"));
    }
}
