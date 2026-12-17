use keyring::{Entry, Error};

use crate::passwords::{Password, PasswordStore, StoreFailed};

pub const SERVICE: &str = "ptt-gpui";

pub struct CredentialManager {
    service: String,
}

impl CredentialManager {
    pub fn new(service: &str) -> Self {
        Self {
            service: service.to_owned(),
        }
    }

    fn entry(&self, name: &str) -> Result<Entry, StoreFailed> {
        Entry::new(&self.service, name).map_err(|error| failed("open", &error))
    }
}

impl PasswordStore for CredentialManager {
    fn read(&self, name: &str) -> Result<Option<Password>, StoreFailed> {
        match self.entry(name)?.get_password() {
            Ok(text) => Password::new(&text).map(Some).map_err(|_| {
                tracing::error!("the saved password is not one that can be typed");
                StoreFailed
            }),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(failed("read", &error)),
        }
    }

    fn write(&self, name: &str, password: &Password) -> Result<(), StoreFailed> {
        self.entry(name)?
            .set_password(password.reveal())
            .map_err(|error| failed("save", &error))
    }

    fn delete(&self, name: &str) -> Result<(), StoreFailed> {
        match self.entry(name)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(failed("delete", &error)),
        }
    }
}

fn failed(what: &str, error: &Error) -> StoreFailed {
    match error {
        Error::PlatformFailure(reason) | Error::NoStorageAccess(reason) => {
            tracing::error!("could not {what} a saved password: {reason}");
        }
        _ => tracing::error!("could not {what} a saved password"),
    }
    StoreFailed
}
