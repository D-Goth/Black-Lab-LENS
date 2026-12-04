use crate::protocol::random_token;

const SERVICE: &str = "fr.black-lab.lens";
const ACCOUNT: &str = "aura-password";

#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("trousseau du système : {0}")]
    Keyring(String),
    #[error("tirage aléatoire indisponible : {0}")]
    Random(String),
}

// [AUR-12]
#[derive(Debug, Default, Clone, Copy)]
pub struct Vault;

impl Vault {
    fn entry() -> Result<keyring::Entry, VaultError> {
        keyring::Entry::new(SERVICE, ACCOUNT).map_err(|e| VaultError::Keyring(e.to_string()))
    }

    pub fn get() -> Result<Option<String>, VaultError> {
        match Self::entry()?.get_password() {
            Ok(p) => Ok(Some(p)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(VaultError::Keyring(e.to_string())),
        }
    }

    pub fn set(password: &str) -> Result<(), VaultError> {
        Self::entry()?
            .set_password(password)
            .map_err(|e| VaultError::Keyring(e.to_string()))
    }

    pub fn delete() -> Result<(), VaultError> {
        match Self::entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(VaultError::Keyring(e.to_string())),
        }
    }
}

// [AUR-13]
pub fn random_password() -> Result<String, VaultError> {
    let token = random_token().map_err(|e| VaultError::Random(e.to_string()))?;
    Ok(token
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(24)
        .collect())
}

#[cfg(test)]
mod tests {
    #[test]
    fn mot_de_passe_genere() {
        let p = super::random_password().unwrap();
        assert!(p.len() >= 20);
        assert!(p.chars().all(|c| c.is_ascii_alphanumeric()));
    }
}
