use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::passwords::{Password, PasswordStore, StoreFailed};

const LONGEST_NAME_TO_WRITE: usize = 512;
const LONGEST_NAME: usize = 513;
const MOST_BYTES_IN_UTF_16: usize = 2560;

#[derive(Default)]
struct Contents {
    refuses_to_read: bool,
    saved: HashMap<String, Password>,
    refuses_to_write: bool,
    refuses_to_delete: bool,
}

#[derive(Clone, Default)]
pub struct PasswordsInMemory(Rc<RefCell<Contents>>);

impl PasswordsInMemory {
    pub fn password(&self, name: &str) -> Option<String> {
        let contents = self.0.borrow();
        contents
            .saved
            .get(name)
            .map(|password| password.reveal().to_owned())
    }

    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = self.0.borrow().saved.keys().cloned().collect();
        names.sort();
        names
    }

    pub fn refuse_to_read(&self, refuses: bool) {
        self.0.borrow_mut().refuses_to_read = refuses;
    }

    pub fn refuse_to_write(&self, refuses: bool) {
        self.0.borrow_mut().refuses_to_write = refuses;
    }

    pub fn refuse_to_delete(&self, refuses: bool) {
        self.0.borrow_mut().refuses_to_delete = refuses;
    }
}

impl PasswordStore for PasswordsInMemory {
    fn read(&self, name: &str) -> Result<Option<Password>, StoreFailed> {
        let contents = self.0.borrow();
        if contents.refuses_to_read || is_too_long(name) {
            return Err(StoreFailed);
        }
        Ok(contents.saved.get(name).cloned())
    }

    fn write(&self, name: &str, password: &Password) -> Result<(), StoreFailed> {
        let mut contents = self.0.borrow_mut();
        let does_not_fit = name.len() > LONGEST_NAME_TO_WRITE
            || size_of_val(&*utf_16(password)) > MOST_BYTES_IN_UTF_16;
        if contents.refuses_to_write || does_not_fit {
            return Err(StoreFailed);
        }
        contents.saved.insert(name.to_owned(), password.clone());
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), StoreFailed> {
        let mut contents = self.0.borrow_mut();
        if contents.refuses_to_delete || is_too_long(name) {
            return Err(StoreFailed);
        }
        contents.saved.remove(name);
        Ok(())
    }
}

fn utf_16(password: &Password) -> Vec<u16> {
    password.reveal().encode_utf16().collect()
}

fn is_too_long(name: &str) -> bool {
    name.len() > LONGEST_NAME
}
