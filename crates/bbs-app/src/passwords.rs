use std::{cell::RefCell, collections::HashMap, fmt};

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

#[derive(Default)]
pub struct Passwords {
    store: Option<Box<dyn PasswordStore>>,
    known: RefCell<HashMap<String, bool>>,
}

impl Passwords {
    pub fn kept_in(store: impl PasswordStore + 'static) -> Self {
        Self {
            store: Some(Box::new(store)),
            known: RefCell::default(),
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

    pub fn is_saved(&self, site: &Site) -> bool {
        let name = site.password_name();
        let known = self.known.borrow().get(&name).copied();
        known.unwrap_or_else(|| matches!(self.read(site), Ok(Some(_))))
    }

    pub fn look_again(&self) {
        self.known.borrow_mut().clear();
    }

    pub fn read(&self, site: &Site) -> Result<Option<Password>, StoreFailed> {
        let Some(store) = &self.store else {
            return Ok(None);
        };
        let name = site.password_name();
        let password = store.read(&name);
        let is_saved = matches!(password, Ok(Some(_)));
        self.known.borrow_mut().insert(name, is_saved);
        password
    }

    pub fn save(&self, site: &Site, password: &Password) -> Result<(), StoreFailed> {
        let store = self.store.as_ref().ok_or(StoreFailed)?;
        let name = site.password_name();
        store.write(&name, password)?;
        self.known.borrow_mut().insert(name, true);
        Ok(())
    }

    pub fn delete(&self, site: &Site) -> Result<(), StoreFailed> {
        let Some(store) = &self.store else {
            return Ok(());
        };
        let name = site.password_name();
        store.delete(&name)?;
        self.known.borrow_mut().insert(name, false);
        Ok(())
    }
}
