use bbs_app::{
    passwords::{Password, PasswordError, PasswordStore},
    passwords_in_memory::PasswordsInMemory,
};

const NAME: &str = "wss://example.invalid/bbs";
const OTHER_NAME: &str = "wss://other.invalid/bbs";

fn password(text: &str) -> Password {
    Password::new(text).unwrap()
}

fn each_name_keeps_one_password_until_it_is_deleted(store: &dyn PasswordStore) {
    assert_eq!(store.read(NAME), Ok(None));
    assert_eq!(store.delete(NAME), Ok(()));
    for text in ["hunter2", "a longer one: ~!@ #"] {
        assert_eq!(store.write(NAME, &password(text)), Ok(()));
        assert_eq!(store.read(NAME), Ok(Some(password(text))));
    }
    assert_eq!(store.read(OTHER_NAME), Ok(None));
    assert_eq!(store.delete(NAME), Ok(()));
    assert_eq!(store.read(NAME), Ok(None));
}

#[test]
fn passwords_in_memory_behave_like_a_store() {
    each_name_keeps_one_password_until_it_is_deleted(&PasswordsInMemory::default());
}

#[cfg(windows)]
mod in_the_real_credential_manager {
    use bbs_app::{credential_manager::CredentialManager, passwords::StoreFailed};

    use super::*;

    struct RemovedAfterwards(CredentialManager);

    impl RemovedAfterwards {
        fn new(test: &str) -> Self {
            let process = std::process::id();
            Self(CredentialManager::new(&format!(
                "ptt-gpui-test-{test}-{process}"
            )))
        }
    }

    impl Drop for RemovedAfterwards {
        fn drop(&mut self) {
            let _ = self.0.delete(NAME);
            let _ = self.0.delete(OTHER_NAME);
        }
    }

    #[test]
    fn it_behaves_like_a_store() {
        each_name_keeps_one_password_until_it_is_deleted(&RemovedAfterwards::new("store").0);
    }

    #[test]
    fn a_password_too_long_for_windows_is_refused_and_nothing_is_kept() {
        let store = RemovedAfterwards::new("long");
        let too_long = password(&"x".repeat(3000));
        assert_eq!(store.0.write(NAME, &too_long), Err(StoreFailed));
        assert_eq!(store.0.read(NAME), Ok(None));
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
