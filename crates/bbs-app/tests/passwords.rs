use bbs_app::{
    passwords::{Password, PasswordError, PasswordStore, StoreFailed},
    passwords_in_memory::PasswordsInMemory,
};

const NAME: &str = "wss://example.invalid/bbs";
const OTHER_NAME: &str = "wss://other.invalid/bbs";
const FAKE_PASSWORDS: [&str; 2] = ["hunter2", "a longer one: ~!@ #"];
const LONGEST_NAME_LENGTH: usize = 512;

fn password(text: &str) -> Password {
    Password::new(text).unwrap()
}

fn longest_name() -> String {
    "n".repeat(LONGEST_NAME_LENGTH)
}

fn shown_without_real_passwords(read: &Result<Option<Password>, StoreFailed>) -> String {
    match read {
        Ok(Some(found)) if FAKE_PASSWORDS.contains(&found.reveal()) => {
            format!("Ok(Some({:?}))", found.reveal())
        }
        other => format!("{other:?}"),
    }
}

#[track_caller]
fn assert_reads(store: &dyn PasswordStore, name: &str, expected: Option<&str>) {
    let read = store.read(name);
    let expected = Ok(expected.map(password));
    assert!(
        read == expected,
        "read {}, expected {}",
        shown_without_real_passwords(&read),
        shown_without_real_passwords(&expected)
    );
}

fn each_name_keeps_one_password_until_it_is_deleted(store: &dyn PasswordStore) {
    assert_reads(store, NAME, None);
    assert_eq!(store.delete(NAME), Ok(()));
    for text in FAKE_PASSWORDS {
        assert_eq!(store.write(NAME, &password(text)), Ok(()));
        assert_reads(store, NAME, Some(text));
    }
    assert_reads(store, OTHER_NAME, None);
    assert_eq!(store.delete(NAME), Ok(()));
    assert_reads(store, NAME, None);
}

fn what_does_not_fit_is_refused_and_nothing_is_kept(store: &dyn PasswordStore) {
    let [fake, _] = FAKE_PASSWORDS;
    let longest = password(&"x".repeat(1280));
    let too_long = password(&"x".repeat(1281));
    assert_eq!(store.write(NAME, &too_long), Err(StoreFailed));
    assert_reads(store, NAME, None);
    assert_eq!(store.write(NAME, &longest), Ok(()));
    assert_eq!(store.write(NAME, &too_long), Err(StoreFailed));
    assert_eq!(store.read(NAME), Ok(Some(longest)));

    let longest_name = longest_name();
    assert_eq!(store.write(&longest_name, &password(fake)), Ok(()));
    assert_reads(store, &longest_name, Some(fake));
    assert_eq!(store.delete(&longest_name), Ok(()));
    let too_long_to_write = "n".repeat(LONGEST_NAME_LENGTH + 1);
    assert_eq!(
        store.write(&too_long_to_write, &password(fake)),
        Err(StoreFailed)
    );
    assert_reads(store, &too_long_to_write, None);
    assert_eq!(store.delete(&too_long_to_write), Ok(()));
    let too_long_name = "n".repeat(LONGEST_NAME_LENGTH + 2);
    assert_eq!(
        store.write(&too_long_name, &password(fake)),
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
    use std::{
        ops::Deref,
        sync::{Mutex, MutexGuard, PoisonError},
    };

    use bbs_app::{
        credential_manager::{CredentialManager, SERVICE},
        passwords::Passwords,
    };
    use windows::{
        Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredDeleteW},
        core::HSTRING,
    };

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
            for name in [NAME, OTHER_NAME, &longest_name()] {
                let _ = self.store.delete(name);
            }
        }
    }

    impl Deref for RemovedBeforeAndAfter {
        type Target = CredentialManager;

        fn deref(&self) -> &CredentialManager {
            &self.store
        }
    }

    impl Drop for RemovedBeforeAndAfter {
        fn drop(&mut self) {
            self.remove_what_the_tests_write();
        }
    }

    #[test]
    fn it_behaves_like_a_store() {
        each_name_keeps_one_password_until_it_is_deleted(&*RemovedBeforeAndAfter::new("store"));
    }

    #[test]
    fn it_refuses_what_passwords_in_memory_refuse() {
        what_does_not_fit_is_refused_and_nothing_is_kept(&*RemovedBeforeAndAfter::new("long"));
    }

    #[test]
    fn the_program_keeps_its_passwords_there_as_ptt_gpui() {
        assert!(Passwords::of_this_computer().can_be_saved());
        assert_eq!(SERVICE, "ptt-gpui");
    }

    #[test]
    fn a_password_is_named_after_the_address_and_the_service() {
        let credentials = RemovedBeforeAndAfter::new("named");
        let [fake, _] = FAKE_PASSWORDS;
        assert_eq!(credentials.write(NAME, &password(fake)), Ok(()));
        let name = HSTRING::from(format!("{NAME}.{}", credentials.service()));
        unsafe { CredDeleteW(&name, CRED_TYPE_GENERIC, None) }.unwrap();
        assert_reads(&*credentials, NAME, None);
    }

    #[test]
    fn a_password_this_program_could_not_have_saved_is_an_error_and_can_be_deleted() {
        let credentials = RemovedBeforeAndAfter::new("unreadable");
        let service = credentials.service();
        keyring::Entry::new(service, NAME)
            .unwrap()
            .set_password("密碼")
            .unwrap();
        assert_eq!(credentials.read(NAME), Err(StoreFailed));
        assert_eq!(credentials.delete(NAME), Ok(()));
        assert_reads(&*credentials, NAME, None);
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
