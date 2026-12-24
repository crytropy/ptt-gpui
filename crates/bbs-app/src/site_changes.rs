use gpui::{App, Entity};

use crate::{
    passwords::{Password, Passwords, SavedPassword},
    settings_store::SettingsStore,
    site::Site,
};

pub enum PasswordChoice {
    LeaveAsItIs,
    Save(Password),
    DoNotSave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteChangeError {
    PasswordNotSaved,
    PasswordNotDeleted,
}

pub fn put_site(
    replacing: Option<&Site>,
    site: Site,
    choice: PasswordChoice,
    store: &Entity<SettingsStore>,
    passwords: &Entity<Passwords>,
    cx: &mut App,
) -> Result<(), SiteChangeError> {
    store.update(cx, |store, cx| store.reread(cx));
    let settings = store.read(cx).settings();
    let moved_from = replacing
        .filter(|old| old.password_name() != site.password_name())
        .filter(|old| !settings.has_another_site_at_the_address_of(old));
    passwords.update(cx, |passwords, cx| {
        cx.notify();
        match &choice {
            PasswordChoice::LeaveAsItIs => {}
            PasswordChoice::Save(password) => passwords
                .save(&site, password)
                .map_err(|_| SiteChangeError::PasswordNotSaved)?,
            PasswordChoice::DoNotSave => {
                if passwords.look_for(&site) != SavedPassword::Missing {
                    passwords
                        .delete(&site)
                        .map_err(|_| SiteChangeError::PasswordNotDeleted)?;
                }
            }
        }
        if let Some(old) = moved_from
            && passwords.delete(old).is_err()
        {
            let _ = passwords.delete(&site);
            return Err(SiteChangeError::PasswordNotDeleted);
        }
        Ok(())
    })?;
    store.update(cx, |store, cx| {
        store.change(|settings| settings.put_site(replacing, site), cx);
    });
    Ok(())
}

pub fn remove_site(
    site: &Site,
    store: &Entity<SettingsStore>,
    passwords: &Entity<Passwords>,
    cx: &mut App,
) -> Result<(), SiteChangeError> {
    store.update(cx, |store, cx| store.reread(cx));
    let settings = store.read(cx).settings();
    if !settings.has_another_site_at_the_address_of(site) {
        passwords.update(cx, |passwords, cx| {
            cx.notify();
            passwords
                .delete(site)
                .map_err(|_| SiteChangeError::PasswordNotDeleted)
        })?;
    }
    store.update(cx, |store, cx| {
        store.change(|settings| settings.remove_site(site), cx);
    });
    Ok(())
}
