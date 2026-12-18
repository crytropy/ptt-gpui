use bbs_app::{
    passwords::{Password, PasswordError, PasswordStore, StoreFailed},
    passwords_in_memory::PasswordsInMemory,
};

const NAME: &str = "wss://example.invalid/bbs";
const OTHER_NAME: &str = "wss://other.invalid/bbs";
const FAKE_PASSWORDS: [&str; 2] = ["hunter2", "a longer one: ~!@ #"];

fn password(text: &str) -> Password {
    Password::new(text).unwrap()
}

fn shown_without_real_passwords(read: Result<Option<Password>, StoreFailed>) -> String {
    match read {
        Ok(Some(found)) if FAKE_PASSWORDS.contains(&found.reveal()) => {
            format!("Ok(Some({:?}))", found.reveal())
        }
        other => format!("{other:?}"),
    }
}

fn each_name_keeps_one_password_until_it_is_deleted(store: &dyn PasswordStore) {
    assert_eq!(
        shown_without_real_passwords(store.read(NAME)),
        shown_without_real_passwords(Ok(None))
    );
    assert_eq!(store.delete(NAME), Ok(()));
    for text in FAKE_PASSWORDS {
        assert_eq!(store.write(NAME, &password(text)), Ok(()));
        assert_eq!(
            shown_without_real_passwords(store.read(NAME)),
            shown_without_real_passwords(Ok(Some(password(text))))
        );
    }
    assert_eq!(
        shown_without_real_passwords(store.read(OTHER_NAME)),
        shown_without_real_passwords(Ok(None))
    );
    assert_eq!(store.delete(NAME), Ok(()));
    assert_eq!(
        shown_without_real_passwords(store.read(NAME)),
        shown_without_real_passwords(Ok(None))
    );
}

fn what_does_not_fit_is_refused_and_nothing_is_kept(store: &dyn PasswordStore) {
    let longest = password(&"x".repeat(1280));
    let too_long = password(&"x".repeat(1281));
    assert_eq!(store.write(NAME, &too_long), Err(StoreFailed));
    assert_eq!(
        shown_without_real_passwords(store.read(NAME)),
        shown_without_real_passwords(Ok(None))
    );
    assert_eq!(store.write(NAME, &longest), Ok(()));
    assert_eq!(store.write(NAME, &too_long), Err(StoreFailed));
    assert_eq!(store.read(NAME), Ok(Some(longest)));

    let longest_name = "n".repeat(512);
    assert_eq!(store.write(&longest_name, &password("hunter2")), Ok(()));
    assert_eq!(store.read(&longest_name), Ok(Some(password("hunter2"))));
    assert_eq!(store.delete(&longest_name), Ok(()));
    let too_long_to_write = "n".repeat(513);
    assert_eq!(
        store.write(&too_long_to_write, &password("hunter2")),
        Err(StoreFailed)
    );
    assert_eq!(store.read(&too_long_to_write), Ok(None));
    assert_eq!(store.delete(&too_long_to_write), Ok(()));
    let too_long_name = "n".repeat(514);
    assert_eq!(
        store.write(&too_long_name, &password("hunter2")),
        Err(StoreFailed)
    );
    assert_eq!(store.read(&too_long_name), Err(StoreFailed));
    assert_eq!(store.delete(&too_long_name), Err(StoreFailed));
}

#[test]
fn passwords_in_memory_behave_like_a_store() {
    each_name_keeps_one_password_until_it_is_deleted(&PasswordsInMemory::default());
    what_does_not_fit_is_refused_and_nothing_is_kept(&PasswordsInMemory::default());
}

#[cfg(windows)]
mod in_the_real_credential_manager {
    use std::sync::{Mutex, MutexGuard, PoisonError};

    use bbs_app::credential_manager::CredentialManager;

    use super::*;

    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    struct RemovedBeforeAndAfter {
        store: CredentialManager,
        service: String,
        _turn: MutexGuard<'static, ()>,
    }

    impl RemovedBeforeAndAfter {
        fn new(test: &str) -> Self {
            let turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
            let service = format!("ptt-gpui-test-{test}-{}", std::process::id());
            let this = Self {
                store: CredentialManager::new(&service),
                service,
                _turn: turn,
            };
            this.remove_what_the_tests_write();
            this
        }

        fn service(&self) -> &str {
            &self.service
        }

        fn remove_what_the_tests_write(&self) {
            for name in [NAME, OTHER_NAME, &"n".repeat(512)] {
                let _ = self.store.delete(name);
            }
        }
    }

    impl Drop for RemovedBeforeAndAfter {
        fn drop(&mut self) {
            self.remove_what_the_tests_write();
        }
    }

    #[test]
    fn it_behaves_like_a_store() {
        each_name_keeps_one_password_until_it_is_deleted(
            &RemovedBeforeAndAfter::new("store").store,
        );
    }

    #[test]
    fn it_refuses_what_passwords_in_memory_refuse() {
        what_does_not_fit_is_refused_and_nothing_is_kept(&RemovedBeforeAndAfter::new("long").store);
    }

    #[test]
    fn a_password_this_program_could_not_have_saved_is_an_error_and_can_be_deleted() {
        let store = RemovedBeforeAndAfter::new("unreadable");
        let service = store.service();
        keyring::Entry::new(service, NAME)
            .unwrap()
            .set_password("密碼")
            .unwrap();
        assert_eq!(store.store.read(NAME), Err(StoreFailed));
        assert_eq!(store.store.delete(NAME), Ok(()));
        assert_eq!(store.store.read(NAME), Ok(None));
    }
}

#[test]
fn only_what_a_keyboard_types_without_an_input_method_is_a_password() {
    assert_eq!(Password::new(""), Err(PasswordError::Empty));
    for text in ["密碼", "ｈｕｎｔｅｒ２", "hunter2\r", "\u{1b}[A"] {
        assert_eq!(Password::new(text), Err(PasswordError::NotTypeable));
    }
}

#[test]
fn a_password_does_not_show_itself() {
    let shown = format!("{:?} {:?}", password("hunter2"), Some(password("hunter2")));
    assert!(!shown.contains("hunter2"), "{shown}");
}
