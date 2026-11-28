use crate::{CredentialError, CredentialStore, Platform, Secret};

const SERVICE: &str = "fr.black-lab.lens";

// [PLT-09]
#[derive(Debug, Default)]
pub struct KeyringStore;

impl KeyringStore {
    fn entry(platform: Platform) -> Result<keyring::Entry, CredentialError> {
        keyring::Entry::new(SERVICE, platform.key()).map_err(map_error)
    }
}

// [PLT-10]
fn map_error(err: keyring::Error) -> CredentialError {
    match err {
        keyring::Error::NoStorageAccess(_) => CredentialError::Denied,
        other => CredentialError::Unavailable(other.to_string()),
    }
}

impl CredentialStore for KeyringStore {
    fn get(&self, platform: Platform) -> Result<Option<Secret>, CredentialError> {
        match Self::entry(platform)?.get_password() {
            Ok(value) => Ok(Some(Secret::new(value))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(map_error(err)),
        }
    }

    fn set(&mut self, platform: Platform, secret: Secret) -> Result<(), CredentialError> {
        Self::entry(platform)?
            .set_password(secret.expose())
            .map_err(map_error)
    }

    fn delete(&mut self, platform: Platform) -> Result<(), CredentialError> {
        match Self::entry(platform)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(map_error(err)),
        }
    }
}
