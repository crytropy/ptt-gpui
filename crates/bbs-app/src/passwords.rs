use std::fmt;

use crate::site::Site;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasswordError {
    Empty,
    NotTypeable,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Password(String);

impl Password {
    pub fn new(text: &str) -> Result<Self, PasswordError> {
        if text.is_empty() {
            return Err(PasswordError::Empty);
        }
        let can_be_typed = |character: char| character == ' ' || character.is_ascii_graphic();
        if !text.chars().all(can_be_typed) {
            return Err(PasswordError::NotTypeable);
        }
        Ok(Self(text.to_owned()))
    }

    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Password(hidden)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreFailed;

pub trait PasswordStore {
    fn read(&self, name: &str) -> Result<Option<Password>, StoreFailed>;
    fn write(&self, name: &str, password: &Password) -> Result<(), StoreFailed>;
    fn delete(&self, name: &str) -> Result<(), StoreFailed>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavedPassword {
    Missing,
    Present,
    Unreadable,
}

#[derive(Default)]
pub struct Passwords {
    store: Option<Box<dyn PasswordStore>>,
}

impl Passwords {
    pub fn kept_in(store: impl PasswordStore + 'static) -> Self {
        Self {
            store: Some(Box::new(store)),
        }
    }

    pub fn of_this_computer() -> Self {
        #[cfg(windows)]
        let passwords = Self::kept_in(crate::credential_manager::CredentialManager::new(
            crate::credential_manager::SERVICE,
        ));
        #[cfg(not(windows))]
        let passwords = Self::default();
        passwords
    }

    pub fn can_be_saved(&self) -> bool {
        self.store.is_some()
    }

    pub fn look_for(&self, site: &Site) -> SavedPassword {
        match self.read(site) {
            Ok(Some(_)) => SavedPassword::Present,
            Ok(None) => SavedPassword::Missing,
            Err(StoreFailed) => SavedPassword::Unreadable,
        }
    }

    pub fn read(&self, site: &Site) -> Result<Option<Password>, StoreFailed> {
        match &self.store {
            Some(store) => store.read(&site.password_name()),
            None => Ok(None),
        }
    }

    pub fn save(&self, site: &Site, password: &Password) -> Result<(), StoreFailed> {
        let store = self.store.as_ref().ok_or(StoreFailed)?;
        store.write(&site.password_name(), password)
    }

    pub fn delete(&self, site: &Site) -> Result<(), StoreFailed> {
        match &self.store {
            Some(store) => store.delete(&site.password_name()),
            None => Ok(()),
        }
    }
}
