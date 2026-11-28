use crate::{OutputError, Service};

const VAULT_SERVICE: &str = "fr.black-lab.lens";

// [OUT-07]
#[derive(Debug, Default, Clone, Copy)]
pub struct StreamKeyVault;

impl StreamKeyVault {
    fn entry(service: Service) -> Result<keyring::Entry, OutputError> {
        keyring::Entry::new(VAULT_SERVICE, &format!("stream-key-{}", service.key()))
            .map_err(|e| OutputError::Vault(e.to_string()))
    }

    pub fn get(service: Service) -> Result<Option<String>, OutputError> {
        match Self::entry(service)?.get_password() {
            Ok(key) => Ok(Some(key)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(OutputError::Vault(err.to_string())),
        }
    }

    pub fn set(service: Service, key: &str) -> Result<(), OutputError> {
        crate::validate_stream_key(key)?;
        Self::entry(service)?
            .set_password(key)
            .map_err(|e| OutputError::Vault(e.to_string()))
    }

    pub fn delete(service: Service) -> Result<(), OutputError> {
        match Self::entry(service)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(OutputError::Vault(err.to_string())),
        }
    }
}
