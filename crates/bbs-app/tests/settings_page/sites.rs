use std::slice;

use bbs_app::{
    passwords::{Password, PasswordStore, StoreFailed},
    site_changes::{PasswordChoice, put_site, remove_site},
    site_form::{
        ACCOUNT_FIELD, ADDRESS_FIELD, AUTO_LOGIN_BOX, CANCEL_BUTTON, FORM_ERROR, PASSWORD_FIELD,
        SAVE_BUTTON, SAVE_PASSWORD_BOX,
    },
    site_list::{ADD_BUTTON, UNREADABLE_PASSWORD},
    site_removal::{self, KEEP_BUTTON, PASSWORD_STAYS, REMOVAL_ERROR, REMOVE_BUTTON},
};

use gpui::ClipboardItem;

use super::*;

const PTT: &str = "wss://ws.ptt.cc/bbs";
const PTT_SSH: &str = "ssh://bbsu@ptt.cc";
const OTHER: &str = "wss://example.invalid/bbs";

impl Program<'_> {
    fn addresses(&mut self) -> Vec<String> {
        let restarted = self.after_a_restart();
        assert_eq!(restarted, self.settings());
        restarted
            .sites
            .iter()
            .map(|site| site.address().to_owned())
            .collect()
    }

    fn shows(&mut self, id: &'static str) -> bool {
        self.draw();
        self.cx.debug_bounds(id).is_some()
    }

    fn has_form(&mut self) -> bool {
        self.draw();
        self.cx
            .update(|window, _| window.try_find(SAVE_BUTTON).is_some())
    }

    fn save_a_password_for_ptt(&mut self, password: &str) {
        self.click(&format!("編輯 {PTT}"));
        self.click_on(SAVE_PASSWORD_BOX);
        self.type_into(PASSWORD_FIELD, password);
        self.click_on(SAVE_BUTTON);
        assert!(!self.has_form());
    }
}

#[gpui::test]
fn a_site_is_added_changed_and_removed(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.click_on(ADD_BUTTON);
    program.type_into(ADDRESS_FIELD, OTHER);
    program.click_on(SAVE_BUTTON);
    assert_eq!(program.addresses(), [PTT, PTT_SSH, OTHER]);

    program.click(&format!("編輯 {OTHER}"));
    program.type_into(ADDRESS_FIELD, "wss://moved.invalid/bbs");
    program.press("enter");
    assert!(!program.has_form());
    assert_eq!(
        program.addresses(),
        [PTT, PTT_SSH, "wss://moved.invalid/bbs"]
    );

    program.click(&format!("刪除 {PTT}"));
    program.click_on(REMOVE_BUTTON);
    assert_eq!(program.addresses(), [PTT_SSH, "wss://moved.invalid/bbs"]);
}

#[gpui::test]
fn what_is_typed_without_clicking_a_field_goes_after_what_is_already_in_it(
    cx: &mut TestAppContext,
) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.click_on(ADD_BUTTON);
    program.cx.simulate_input("example.invalid/bbs");
    program.press("enter");
    assert!(!program.has_form());
    assert_eq!(program.addresses(), [PTT, PTT_SSH, OTHER]);

    program.click(&format!("編輯 {OTHER}"));
    program.type_into(ACCOUNT_FIELD, "Noir");
    program.press("enter");
    program.click(&format!("編輯 {OTHER}"));
    program.cx.simulate_input("?a=b");
    program.press("tab tab tab");
    program.cx.simulate_input("3068");
    program.press("enter");
    let changed = program.after_a_restart().sites.remove(2);
    assert_eq!(changed.address(), format!("{OTHER}?a=b"));
    assert_eq!(changed.account(), "Noir3068");
}

#[gpui::test]
fn a_whole_address_pasted_without_clicking_the_field_is_the_address(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    for (address, connection) in [(OTHER, "WebSocket"), ("ssh://bbs@example.invalid", "SSH")] {
        let copied = ClipboardItem::new_string(address.to_owned());
        program.cx.write_to_clipboard(copied);
        program.click_on(ADD_BUTTON);
        program.press("secondary-v");
        program.click(connection);
        program.click_on(SAVE_BUTTON);
        assert!(!program.has_form(), "{address}");
        assert_eq!(program.addresses().last().unwrap(), address);
    }
}

#[gpui::test]
fn a_scheme_in_front_of_another_one_is_left_out_of_the_address(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.click_on(ADD_BUTTON);
    program.type_into(ADDRESS_FIELD, " WSS:// SSH://bbs@example.invalid");
    program.click("SSH");
    program.click_on(SAVE_BUTTON);
    assert_eq!(
        program.addresses(),
        [PTT, PTT_SSH, "SSH://bbs@example.invalid"]
    );
}

#[gpui::test]
fn the_list_is_also_the_connection_page_of_the_settings(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_settings();
    let edit = format!("編輯 {PTT}");
    assert!(!program.labels().contains(&edit));
    program.click("連線");
    assert!(program.labels().contains(&edit));
    program.press("escape");
    program.open_settings();
    assert!(!program.labels().contains(&edit));
}

#[gpui::test]
fn the_list_says_which_site_is_next_and_where_a_password_is_saved(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    assert!(program.shows("WebSocket・Big5-UAO・下次打開連這個"));
    assert!(program.shows("SSH・UTF-8"));
    program.save_a_password_for_ptt("hunter2");
    assert!(program.shows("WebSocket・Big5-UAO・存了密碼・下次打開連這個"));
    assert!(program.shows("SSH・UTF-8"));
}

#[gpui::test]
fn an_emptied_list_shows_both_ptt_sites(cx: &mut TestAppContext) {
    let mut program = Program::start_with(Some("sites = []"), true, cx);
    program.open_sites();
    let labels = program.labels();
    for address in [PTT, PTT_SSH] {
        assert!(labels.contains(&format!("編輯 {address}")), "{address}");
    }
}

#[gpui::test]
fn an_address_that_is_wrong_or_already_listed_keeps_the_form_open(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.click_on(ADD_BUTTON);
    for address in ["ws://example.invalid/bbs", "wss://", "WSS://WS.PTT.CC/bbs"] {
        program.type_into(ADDRESS_FIELD, address);
        assert!(!program.shows(FORM_ERROR));
        program.press("enter");
        assert!(program.shows(FORM_ERROR), "{address}");
        assert_eq!(program.settings(), Settings::default());
    }
    program.click_on(CANCEL_BUTTON);
    assert!(!program.has_form());
    assert_eq!(program.settings(), Settings::default());
}

#[gpui::test]
fn a_site_can_connect_over_ssh_in_utf_8(cx: &mut TestAppContext) {
    let address = "ssh://bbs@example.invalid";
    let mut program = Program::start(cx);
    program.open_sites();
    program.click_on(ADD_BUTTON);
    program.type_into(ADDRESS_FIELD, address);
    program.click("SSH");
    program.click("UTF-8");
    program.click_on(SAVE_BUTTON);
    assert!(!program.has_form());
    let added = Site::new(ConnectionKind::Ssh, Encoding::Utf8, address).unwrap();
    assert_eq!(program.settings().sites[2], added);
}

#[gpui::test]
fn editing_a_site_keeps_its_connection_and_encoding(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.click(&format!("編輯 {PTT_SSH}"));
    program.type_into(ACCOUNT_FIELD, "Noir3068");
    program.click_on(SAVE_BUTTON);
    assert!(!program.has_form());
    let edited = Site::ptt_ssh().with_login("Noir3068", false).unwrap();
    assert_eq!(program.after_a_restart().sites, [Site::ptt(), edited]);
}

#[gpui::test]
fn a_site_cannot_be_moved_to_an_address_that_is_already_listed(cx: &mut TestAppContext) {
    let contents = format!("[[sites]]\naddress = \"{PTT}\"\n[[sites]]\naddress = \"{OTHER}\"\n");
    let mut program = Program::start_with(Some(&contents), true, cx);
    program.open_sites();
    program.click(&format!("編輯 {OTHER}"));
    program.type_into(ADDRESS_FIELD, PTT);
    program.click_on(SAVE_BUTTON);
    assert!(program.shows(FORM_ERROR));
    assert_eq!(program.addresses(), [PTT, OTHER]);
}

#[gpui::test]
fn enter_presses_the_button_of_the_form_that_has_the_focus(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    for (back_from_the_address, listed) in [(3, &[PTT, PTT_SSH][..]), (2, &[PTT, PTT_SSH, OTHER])] {
        program.click_on(ADD_BUTTON);
        program.type_into(ADDRESS_FIELD, OTHER);
        for _ in 0..back_from_the_address {
            program.press("shift-tab");
        }
        program.cx.update(|window, cx| window.press("enter", cx));
        assert!(!program.has_form());
        assert_eq!(program.addresses(), listed);
    }
}

#[gpui::test]
fn an_ssh_address_on_a_websocket_site_keeps_the_form_open(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.click_on(ADD_BUTTON);
    program.type_into(ADDRESS_FIELD, "ssh://bbs@example.invalid");
    program.click_on(SAVE_BUTTON);
    assert!(program.shows(FORM_ERROR));
    assert_eq!(program.settings(), Settings::default());
}

#[gpui::test]
fn an_error_goes_away_when_another_connection_or_encoding_is_chosen(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.click_on(ADD_BUTTON);
    program.type_into(ADDRESS_FIELD, "ssh://bbs@example.invalid");
    for choice in ["SSH", "UTF-8"] {
        program.click("WebSocket");
        program.click_on(SAVE_BUTTON);
        assert!(program.shows(FORM_ERROR), "{choice}");
        program.click(choice);
        assert!(!program.shows(FORM_ERROR), "{choice}");
    }
}

#[gpui::test]
fn a_password_is_kept_outside_the_settings_file_and_goes_away_with_its_site(
    cx: &mut TestAppContext,
) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.save_a_password_for_ptt("hunter2");
    assert_eq!(program.kept.password(PTT).as_deref(), Some("hunter2"));

    program.click_on(ADD_BUTTON);
    program.type_into(ADDRESS_FIELD, OTHER);
    program.click_on(SAVE_BUTTON);
    assert_eq!(program.kept.names(), [PTT]);
    let file = fs::read_to_string(&program.path).unwrap();
    assert!(file.contains(OTHER) && !file.contains("hunter2"), "{file}");

    program.click(&format!("刪除 {PTT}"));
    program.click_on(REMOVE_BUTTON);
    assert_eq!(program.addresses(), [PTT_SSH, OTHER]);
    assert!(program.kept.names().is_empty());
}

fn start_with_two_sites_at_one_address(
    cx: &mut TestAppContext,
) -> (Program<'_>, [Site; 2], Entity<Passwords>) {
    let contents = format!(
        "[[sites]]\naddress = \"{OTHER}\"\n\
         [[sites]]\naddress = \"{OTHER}\"\nencoding = \"utf-8\"\n\
         bbs_account = \"Noir3068\"\nauto_login = true\n"
    );
    let program = Program::start_with(Some(&contents), true, cx);
    let password = Password::new("hunter2").unwrap();
    program.kept.write(OTHER, &password).unwrap();
    let passwords = Passwords::kept_in(program.kept.clone());
    let passwords = program.cx.new(|_| passwords);
    let sites = program.settings().sites.try_into().unwrap();
    (program, sites, passwords)
}

#[gpui::test]
fn removing_one_of_two_sites_at_an_address_keeps_the_password_for_the_other(
    cx: &mut TestAppContext,
) {
    let (mut program, [removed, logging_in], passwords) = start_with_two_sites_at_one_address(cx);
    let remove = |program: &mut Program, site: &Site, password_stays: bool| {
        let store = program.store.clone();
        program.cx.update(|window, cx| {
            site_removal::ask(site.clone(), &store, &passwords, window, cx);
        });
        assert_eq!(program.shows(PASSWORD_STAYS), password_stays);
        program.click_on(REMOVE_BUTTON);
    };
    remove(&mut program, &removed, true);
    assert_eq!(program.settings().sites, slice::from_ref(&logging_in));
    assert_eq!(program.kept.password(OTHER).as_deref(), Some("hunter2"));

    remove(&mut program, &logging_in, false);
    assert_eq!(program.addresses(), [PTT, PTT_SSH]);
    assert!(program.kept.names().is_empty());
}

#[gpui::test]
fn moving_one_of_two_sites_at_an_address_keeps_the_password_for_the_other(cx: &mut TestAppContext) {
    let (program, sites, passwords) = start_with_two_sites_at_one_address(cx);
    let moved =
        ["wss://one.invalid", "wss://two.invalid"].map(|address| Site::websocket(address).unwrap());
    for ((old, new), left) in sites.iter().zip(&moved).zip([&[OTHER][..], &[]]) {
        let result = program.cx.update(|_, cx| {
            let choice = PasswordChoice::DoNotSave;
            put_site(
                Some(old),
                new.clone(),
                choice,
                &program.store,
                &passwords,
                cx,
            )
        });
        assert_eq!(result, Ok(()));
        assert_eq!(program.kept.names(), left);
    }
    assert_eq!(program.settings().sites, moved);
}

const PTT_ALONE: &str = "[[sites]]\naddress = \"wss://ws.ptt.cc/bbs\"\n";
const MOVED: &str = "[[sites]]\naddress = \"wss://moved.invalid\"\n";
const OTHER_IN_BIG5: &str = "[[sites]]\naddress = \"wss://example.invalid/bbs\"\n";
const OTHER_IN_UTF_8: &str =
    "[[sites]]\naddress = \"wss://example.invalid/bbs\"\nencoding = \"utf-8\"\n";
const OTHER_IN_CAPITALS: &str =
    "[[sites]]\naddress = \"WSS://EXAMPLE.INVALID/bbs\"\nencoding = \"utf-8\"\n";

struct StaleList {
    windows: TwoWindows,
    kept: PasswordsInMemory,
    passwords: Entity<Passwords>,
    seen: Site,
}

impl StaleList {
    fn of(contents: &str, cx: &mut TestAppContext) -> Self {
        let kept = PasswordsInMemory::default();
        kept.write(OTHER, &Password::new("hunter2").unwrap())
            .unwrap();
        Self {
            windows: TwoWindows::on(Some(contents), cx),
            passwords: cx.new(|_| Passwords::kept_in(kept.clone())),
            kept,
            seen: Site::websocket(OTHER).unwrap(),
        }
    }

    fn after_another_window_chose_utf_8(contents: &str, cx: &mut TestAppContext) -> Self {
        let list = Self::of(contents, cx);
        let in_utf_8 = Site::new(ConnectionKind::Websocket, Encoding::Utf8, OTHER).unwrap();
        let choose = |settings: &mut Settings| settings.put_site(Some(&list.seen), in_utf_8);
        list.windows.change(1, choose, cx);
        list
    }

    fn after_the_file_was_edited_to(contents: &str, cx: &mut TestAppContext) -> Self {
        let list = Self::of(OTHER_IN_BIG5, cx);
        fs::write(&list.windows.path, contents).unwrap();
        list
    }

    fn remove(&self, cx: &mut TestAppContext) {
        let store = &self.windows.stores[0];
        let result = cx.update(|cx| remove_site(&self.seen, store, &self.passwords, cx));
        assert_eq!(result, Ok(()));
    }

    fn move_to(&self, address: &str, cx: &mut TestAppContext) {
        let (old, new) = (Some(&self.seen), Site::websocket(address).unwrap());
        let (store, choice) = (&self.windows.stores[0], PasswordChoice::DoNotSave);
        let result = cx.update(|cx| put_site(old, new, choice, store, &self.passwords, cx));
        assert_eq!(result, Ok(()));
    }

    fn assert_left(&self, contents: &str, passwords: &[&str], cx: &mut TestAppContext) {
        let expected = toml::from_str(contents).unwrap();
        self.windows.assert_saved_and_shown(0, &expected, cx);
        assert_eq!(self.kept.names(), passwords);
    }
}

#[gpui::test]
fn a_site_whose_encoding_changed_meanwhile_is_removed_together_with_its_password(
    cx: &mut TestAppContext,
) {
    let contents = format!("{PTT_ALONE}{OTHER_IN_BIG5}");
    let list = StaleList::after_another_window_chose_utf_8(&contents, cx);
    list.remove(cx);
    list.assert_left(PTT_ALONE, &[], cx);
}

#[gpui::test]
fn a_site_whose_encoding_changed_meanwhile_is_moved_and_not_listed_twice(cx: &mut TestAppContext) {
    let contents = format!("{OTHER_IN_BIG5}{PTT_ALONE}");
    let list = StaleList::after_another_window_chose_utf_8(&contents, cx);
    list.move_to("wss://moved.invalid", cx);
    list.assert_left(&format!("{MOVED}{PTT_ALONE}"), &[], cx);
}

#[gpui::test]
fn a_site_added_by_hand_meanwhile_at_the_same_address_keeps_the_password(cx: &mut TestAppContext) {
    let both = format!("{OTHER_IN_BIG5}{OTHER_IN_UTF_8}");
    let list = StaleList::after_the_file_was_edited_to(&both, cx);
    list.remove(cx);
    list.assert_left(OTHER_IN_UTF_8, &[OTHER], cx);

    let list = StaleList::after_the_file_was_edited_to(&both, cx);
    list.move_to("wss://moved.invalid", cx);
    list.assert_left(&format!("{MOVED}{OTHER_IN_UTF_8}"), &[OTHER], cx);
}

#[gpui::test]
fn nothing_is_removed_when_it_is_no_longer_clear_which_site_was_meant(cx: &mut TestAppContext) {
    let either = format!("{OTHER_IN_UTF_8}{OTHER_IN_CAPITALS}");
    let list = StaleList::after_the_file_was_edited_to(&either, cx);
    list.remove(cx);
    list.assert_left(&either, &[OTHER], cx);

    list.move_to("wss://moved.invalid", cx);
    list.assert_left(&format!("{either}{MOVED}"), &[OTHER], cx);
}

#[gpui::test]
fn a_change_that_failed_on_a_site_changed_meanwhile_can_be_tried_again(cx: &mut TestAppContext) {
    let contents = format!("{OTHER_IN_BIG5}{PTT_ALONE}");
    let changed_meanwhile = format!("{OTHER_IN_UTF_8}{PTT_ALONE}");
    let mut program = Program::start_with(Some(&contents), true, cx);
    program.open_sites();
    program.click(&format!("編輯 {OTHER}"));
    program.click_on(SAVE_PASSWORD_BOX);
    program.type_into(PASSWORD_FIELD, "hunter2");
    fs::write(&program.path, &changed_meanwhile).unwrap();
    program.kept.refuse_to_write(true);
    program.click_on(SAVE_BUTTON);
    assert!(program.shows(FORM_ERROR));
    program.kept.refuse_to_write(false);
    program.click_on(SAVE_BUTTON);
    assert!(!program.has_form());
    assert_eq!(program.addresses(), [OTHER, PTT]);
    assert_eq!(program.kept.names(), [OTHER]);

    program.click(&format!("刪除 {OTHER}"));
    fs::write(&program.path, &changed_meanwhile).unwrap();
    program.kept.refuse_to_delete(true);
    program.click_on(REMOVE_BUTTON);
    assert!(program.shows(REMOVAL_ERROR));
    assert!(!program.shows(PASSWORD_STAYS));
    program.kept.refuse_to_delete(false);
    program.click_on(REMOVE_BUTTON);
    assert_eq!(program.addresses(), [PTT]);
    assert!(program.kept.names().is_empty());
}

#[gpui::test]
fn a_saved_password_stays_until_it_is_replaced_or_unticked(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.save_a_password_for_ptt("hunter2");

    program.click(&format!("編輯 {PTT}"));
    program.click_on(SAVE_BUTTON);
    assert!(!program.has_form());
    assert_eq!(program.kept.password(PTT).as_deref(), Some("hunter2"));

    program.click(&format!("編輯 {PTT}"));
    program.type_into(PASSWORD_FIELD, "swordfish");
    program.press("enter");
    assert_eq!(program.kept.password(PTT).as_deref(), Some("swordfish"));

    program.click(&format!("編輯 {PTT}"));
    program.click_on(SAVE_PASSWORD_BOX);
    program.click_on(SAVE_BUTTON);
    assert!(program.kept.names().is_empty());
}

#[gpui::test]
fn a_new_encoding_leaves_the_saved_password_alone(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.save_a_password_for_ptt("hunter2");
    program.click(&format!("編輯 {PTT}"));
    program.click("UTF-8");
    program.click_on(SAVE_BUTTON);
    assert_eq!(program.after_a_restart().site().encoding(), Encoding::Utf8);
    assert_eq!(program.kept.password(PTT).as_deref(), Some("hunter2"));
}

#[gpui::test]
fn a_saved_password_does_not_follow_the_site_to_a_new_address(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.save_a_password_for_ptt("hunter2");

    program.click(&format!("編輯 {PTT}"));
    program.type_into(ADDRESS_FIELD, OTHER);
    program.click_on(SAVE_BUTTON);
    assert!(program.shows(FORM_ERROR));
    assert_eq!(program.addresses(), [PTT, PTT_SSH]);
    assert_eq!(program.kept.password(PTT).as_deref(), Some("hunter2"));

    program.type_into(PASSWORD_FIELD, "swordfish");
    program.click_on(SAVE_BUTTON);
    assert_eq!(program.addresses(), [OTHER, PTT_SSH]);
    assert_eq!(program.kept.names(), [OTHER]);
    assert_eq!(program.kept.password(OTHER).as_deref(), Some("swordfish"));
}

#[gpui::test]
fn a_password_that_cannot_be_deleted_keeps_its_site(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.save_a_password_for_ptt("hunter2");
    program.kept.refuse_to_delete(true);

    program.click(&format!("編輯 {PTT}"));
    program.type_into(ADDRESS_FIELD, OTHER);
    program.click_on(SAVE_PASSWORD_BOX);
    program.click_on(SAVE_BUTTON);
    assert!(program.shows(FORM_ERROR));
    program.click_on(CANCEL_BUTTON);

    program.click(&format!("刪除 {PTT}"));
    program.click_on(REMOVE_BUTTON);
    assert!(program.shows(REMOVAL_ERROR));
    assert_eq!(program.addresses(), [PTT, PTT_SSH]);

    program.kept.refuse_to_delete(false);
    program.click_on(REMOVE_BUTTON);
    assert!(!program.shows(REMOVAL_ERROR));
    assert!(program.kept.names().is_empty());
}

struct RefusesToDeleteTheOneForPtt(PasswordsInMemory);

impl PasswordStore for RefusesToDeleteTheOneForPtt {
    fn read(&self, name: &str) -> Result<Option<Password>, StoreFailed> {
        self.0.read(name)
    }

    fn write(&self, name: &str, password: &Password) -> Result<(), StoreFailed> {
        self.0.write(name, password)
    }

    fn delete(&self, name: &str) -> Result<(), StoreFailed> {
        if name == PTT {
            return Err(StoreFailed);
        }
        self.0.delete(name)
    }
}

#[gpui::test]
fn a_password_typed_for_a_new_address_is_taken_back_when_the_old_one_cannot_be_deleted(
    cx: &mut TestAppContext,
) {
    let kept = PasswordsInMemory::default();
    let passwords = Passwords::kept_in(RefusesToDeleteTheOneForPtt(kept.clone()));
    let mut program = Program::start_keeping(kept, passwords, None, true, cx);
    program.open_sites();
    program.save_a_password_for_ptt("hunter2");

    program.click(&format!("編輯 {PTT}"));
    program.type_into(ADDRESS_FIELD, OTHER);
    program.type_into(PASSWORD_FIELD, "swordfish");
    program.click_on(SAVE_BUTTON);
    assert!(program.shows(FORM_ERROR));
    assert_eq!(program.settings(), Settings::default());
    assert_eq!(program.kept.names(), [PTT]);
}

#[gpui::test]
fn a_site_whose_password_cannot_be_saved_is_not_added(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.kept.refuse_to_write(true);
    program.open_sites();
    program.click_on(ADD_BUTTON);
    program.type_into(ADDRESS_FIELD, OTHER);
    program.click_on(SAVE_PASSWORD_BOX);
    program.click_on(SAVE_BUTTON);
    assert!(program.shows(FORM_ERROR));
    for password in ["密碼", "hunter2"] {
        program.type_into(PASSWORD_FIELD, password);
        assert!(!program.shows(FORM_ERROR));
        program.click_on(SAVE_BUTTON);
        assert!(program.shows(FORM_ERROR));
    }
    assert_eq!(program.settings(), Settings::default());
    program.click_on(SAVE_PASSWORD_BOX);
    program.click_on(SAVE_BUTTON);
    assert_eq!(program.addresses(), [PTT, PTT_SSH, OTHER]);
}

#[gpui::test]
fn enter_removes_a_site_only_after_moving_to_that_button(cx: &mut TestAppContext) {
    let mut program = Program::start_with(
        Some(&format!(
            "[[sites]]\naddress = \"{OTHER}\"\n[[sites]]\naddress = \"{PTT}\"\n"
        )),
        true,
        cx,
    );
    program.open_sites();
    for (keys, left) in [(&["enter"][..], 2), (&["tab", "enter"], 1)] {
        program.click(&format!("刪除 {OTHER}"));
        for key in keys {
            program.cx.update(|window, cx| window.press(key, cx));
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
        program.draw();
        let is_open = program
            .cx
            .update(|window, _| window.try_find(KEEP_BUTTON).is_some());
        assert!(!is_open);
        assert_eq!(program.settings().sites.len(), left);
    }
}

#[gpui::test]
fn a_typed_password_cannot_be_read_or_copied_back(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.click(&format!("編輯 {PTT}"));
    program.click_on(SAVE_PASSWORD_BOX);
    program.type_into(PASSWORD_FIELD, "hunter2");
    program.press("secondary-a secondary-c");
    let copied = program
        .cx
        .read_from_clipboard()
        .and_then(|item| item.text());
    assert_eq!(copied, None);
    assert!(!program.labels().join(" ").contains("hunter2"));
}

#[gpui::test]
fn without_a_credential_store_sites_still_work_but_no_password_is_saved(cx: &mut TestAppContext) {
    let nowhere = PasswordsInMemory::default();
    let mut program = Program::start_keeping(nowhere, Passwords::default(), None, true, cx);
    program.open_sites();
    program.click_on(ADD_BUTTON);
    program.type_into(ADDRESS_FIELD, OTHER);
    program.click_on(SAVE_PASSWORD_BOX);
    let has_a_field = program
        .cx
        .update(|window, _| window.try_find(PASSWORD_FIELD).is_some());
    assert!(!has_a_field);
    program.click_on(SAVE_BUTTON);
    program.click(&format!("刪除 {OTHER}"));
    program.click_on(REMOVE_BUTTON);
    assert_eq!(program.addresses(), [PTT, PTT_SSH]);
}

#[gpui::test]
fn a_password_that_cannot_be_read_is_an_error_and_not_a_missing_one(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.save_a_password_for_ptt("hunter2");
    assert!(!program.shows(UNREADABLE_PASSWORD));
    program.press("escape");

    program.kept.refuse_to_read(true);
    program.open_sites();
    assert!(program.shows(UNREADABLE_PASSWORD));
    program.click(&format!("編輯 {PTT}"));
    assert!(program.shows(FORM_ERROR));
    program.click_on(CANCEL_BUTTON);
    program.press("escape");

    program.kept.refuse_to_read(false);
    program.open_sites();
    assert!(!program.shows(UNREADABLE_PASSWORD));
    program.click(&format!("編輯 {PTT}"));
    assert!(!program.shows(FORM_ERROR));
    assert_eq!(program.kept.password(PTT).as_deref(), Some("hunter2"));
}

#[gpui::test]
fn a_password_that_cannot_be_read_is_deleted_by_unticking_it(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.save_a_password_for_ptt("hunter2");
    program.kept.refuse_to_read(true);
    program.click(&format!("編輯 {PTT}"));
    program.click_on(SAVE_PASSWORD_BOX);
    assert!(!program.shows(FORM_ERROR));
    program.click_on(SAVE_BUTTON);
    assert!(!program.has_form());
    assert!(program.kept.names().is_empty());
    assert_eq!(program.addresses(), [PTT, PTT_SSH]);
}

#[gpui::test]
fn a_password_that_cannot_be_read_goes_away_with_its_site(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.save_a_password_for_ptt("hunter2");
    program.kept.refuse_to_read(true);
    program.click(&format!("刪除 {PTT}"));
    program.click_on(REMOVE_BUTTON);
    assert!(program.kept.names().is_empty());
}

#[gpui::test]
fn a_site_that_cannot_be_used_is_mentioned_and_survives_changes(cx: &mut TestAppContext) {
    let contents = format!("[[sites]]\nconnection = \"ssh\"\n[[sites]]\naddress = \"{OTHER}\"\n");
    let mut program = Program::start_with(Some(&contents), true, cx);
    program.open_sites();
    assert!(program.shows(PROBLEM));
    assert_eq!(program.addresses(), [OTHER]);
    program.click(&format!("刪除 {OTHER}"));
    program.click_on(REMOVE_BUTTON);
    assert_eq!(program.addresses(), [PTT, PTT_SSH]);
    assert!(program.shows(PROBLEM));
    let file = fs::read_to_string(&program.path).unwrap();
    assert!(file.contains("connection = \"ssh\""), "{file}");
}

#[gpui::test]
fn automatic_login_is_saved_only_with_an_account_and_a_password(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.click(&format!("編輯 {PTT}"));
    program.click_on(AUTO_LOGIN_BOX);
    let refused = |program: &mut Program, why: &str| {
        program.click_on(SAVE_BUTTON);
        assert!(program.shows(FORM_ERROR), "{why}");
        assert_eq!(program.settings(), Settings::default(), "{why}");
    };
    refused(&mut program, "no account");
    for account in ["Noir 3068", "帳號"] {
        program.type_into(ACCOUNT_FIELD, account);
        assert!(!program.shows(FORM_ERROR));
        refused(&mut program, account);
    }
    program.type_into(ACCOUNT_FIELD, "Noir3068");
    refused(&mut program, "no password");
    program.click_on(SAVE_PASSWORD_BOX);
    program.type_into(PASSWORD_FIELD, "hunter2");
    program.click_on(SAVE_BUTTON);
    assert!(!program.has_form());

    let site = program.after_a_restart().site();
    assert_eq!((site.account(), site.logs_in()), ("Noir3068", true));
    let file = fs::read_to_string(&program.path).unwrap();
    assert!(!file.contains("hunter2"), "{file}");

    program.click(&format!("編輯 {PTT}"));
    program.click_on(SAVE_PASSWORD_BOX);
    program.click_on(SAVE_BUTTON);
    assert!(program.shows(FORM_ERROR));
    assert_eq!(program.kept.names(), [PTT]);
    program.click_on(AUTO_LOGIN_BOX);
    program.click_on(SAVE_BUTTON);
    let site = program.after_a_restart().site();
    assert_eq!((site.account(), site.logs_in()), ("Noir3068", false));
}

#[gpui::test]
fn automatic_login_with_a_password_but_no_account_is_refused(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.click(&format!("編輯 {PTT}"));
    program.click_on(AUTO_LOGIN_BOX);
    program.click_on(SAVE_PASSWORD_BOX);
    program.type_into(PASSWORD_FIELD, "hunter2");
    program.click_on(SAVE_BUTTON);
    assert!(program.shows(FORM_ERROR));
    assert_eq!(program.settings(), Settings::default());
    assert!(program.kept.names().is_empty());
}

#[gpui::test]
fn the_account_follows_the_site_to_a_new_address_but_the_password_does_not(
    cx: &mut TestAppContext,
) {
    let mut program = Program::start(cx);
    program.open_sites();
    program.click(&format!("編輯 {PTT}"));
    program.type_into(ACCOUNT_FIELD, "Noir3068");
    program.click_on(AUTO_LOGIN_BOX);
    program.click_on(SAVE_PASSWORD_BOX);
    program.type_into(PASSWORD_FIELD, "hunter2");
    program.click_on(SAVE_BUTTON);

    program.click(&format!("編輯 {PTT}"));
    program.type_into(ADDRESS_FIELD, OTHER);
    program.click_on(SAVE_BUTTON);
    assert!(program.shows(FORM_ERROR));
    program.type_into(PASSWORD_FIELD, "swordfish");
    program.click_on(SAVE_BUTTON);
    let site = program.after_a_restart().site();
    assert_eq!(site.address(), OTHER);
    assert_eq!((site.account(), site.logs_in()), ("Noir3068", true));
    assert_eq!(program.kept.names(), [OTHER]);
}

#[gpui::test]
fn a_site_whose_automatic_login_was_turned_off_meanwhile_is_still_changed_and_removed(
    cx: &mut TestAppContext,
) {
    let contents = format!(
        "[[sites]]\naddress = \"{PTT}\"\nbbs_account = \"Noir3068\"\nauto_login = true\n\
         [[sites]]\naddress = \"{OTHER}\"\n"
    );
    let mut program = Program::start_with(Some(&contents), true, cx);
    let turn_off = |program: &mut Program| {
        program.store.update(program.cx, |store, cx| {
            store.change(|settings| settings.stop_logging_in_at(PTT), cx);
        });
    };
    program.open_sites();
    program.click(&format!("編輯 {PTT}"));
    turn_off(&mut program);
    program.click_on(SAVE_PASSWORD_BOX);
    program.type_into(PASSWORD_FIELD, "hunter2");
    program.click_on(SAVE_BUTTON);
    assert_eq!(program.addresses(), [PTT, OTHER]);
    assert!(program.settings().site().logs_in());

    program.click(&format!("刪除 {PTT}"));
    turn_off(&mut program);
    program.click_on(REMOVE_BUTTON);
    assert_eq!(program.addresses(), [OTHER]);
}
