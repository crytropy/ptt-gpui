use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::passwords::{Password, PasswordStore, StoreFailed};

#[derive(Default)]
struct Contents {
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

    pub fn refuse_to_write(&self, refuses: bool) {
        self.0.borrow_mut().refuses_to_write = refuses;
    }

    pub fn refuse_to_delete(&self, refuses: bool) {
        self.0.borrow_mut().refuses_to_delete = refuses;
    }
}

impl PasswordStore for PasswordsInMemory {
    fn read(&self, name: &str) -> Result<Option<Password>, StoreFailed> {
        Ok(self.0.borrow().saved.get(name).cloned())
    }

    fn write(&self, name: &str, password: &Password) -> Result<(), StoreFailed> {
        let mut contents = self.0.borrow_mut();
        if contents.refuses_to_write {
            return Err(StoreFailed);
        }
        contents.saved.insert(name.to_owned(), password.clone());
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), StoreFailed> {
        let mut contents = self.0.borrow_mut();
        if contents.refuses_to_delete {
            return Err(StoreFailed);
        }
        contents.saved.remove(name);
        Ok(())
    }
}
