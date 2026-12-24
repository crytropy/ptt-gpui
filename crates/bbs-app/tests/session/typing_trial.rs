use std::time::Duration;

use bbs_app::passwords::Passwords;
use bbs_app::passwords_in_memory::PasswordsInMemory;
use bbs_app::settings::Settings;
use bbs_app::settings_page::SETTINGS_BUTTON;
use bbs_app::settings_store::SettingsStore;
use bbs_app::typing_trial::TypingTrial;
use gpui::{
    AppContext, Entity, EntityInputHandler, Focusable, Modifiers, TestAppContext,
    VisualTestContext, Window, point, px,
};
use gpui_kit::base::Root;
use gpui_kit::component::input::InputState;

use crate::{LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE, WHILE_A_DIALOG_IS_STILL_LEAVING};

struct Trial<'a> {
    trial: Entity<TypingTrial>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Trial<'a> {
    fn open(cx: &'a mut TestAppContext) -> Self {
        cx.update(gpui_kit::init);
        let mut trial = None;
        let store = cx.new(|_| SettingsStore::unsaved(Settings::default()));
        let passwords = cx.new(|_| Passwords::kept_in(PasswordsInMemory::default()));
        let (_, cx) = cx.add_window_view(|window, cx| {
            let opened = cx.new(|cx| TypingTrial::new(window, cx).with_settings(store, passwords));
            trial = Some(opened.clone());
            Root::new(opened, window, cx)
        });
        cx.run_until_parked();
        Self {
            trial: trial.unwrap(),
            cx,
        }
    }

    fn confirm_in<V: EntityInputHandler>(&mut self, typed_into: Entity<V>, text: &str) {
        self.cx.update(|window: &mut Window, cx| {
            typed_into.update(cx, |view, cx| {
                view.replace_and_mark_text_in_range(None, text, None, window, cx);
                view.replace_text_in_range(None, text, window, cx);
            });
        });
        self.cx.run_until_parked();
    }

    fn pass(&mut self, time: Duration) {
        self.cx.executor().advance_clock(time);
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
    }

    fn open_the_settings(&mut self) {
        let button = self.cx.debug_bounds(SETTINGS_BUTTON).unwrap();
        self.cx.simulate_click(button.center(), Modifiers::none());
        self.pass(LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE);
    }

    fn click_beside_the_dialog(&mut self) {
        let beside = point(px(20.0), px(60.0));
        self.cx.simulate_click(beside, Modifiers::none());
    }

    fn type_in_the_field(&mut self) -> Entity<InputState> {
        let field = self
            .trial
            .read_with(self.cx, |trial, _| trial.field().clone());
        self.cx.update(|window, cx| {
            let focus = field.focus_handle(cx);
            window.focus(&focus, cx);
        });
        field
    }

    fn sent(&self) -> String {
        self.trial
            .read_with(self.cx, |trial, _| trial.sent_in_hex())
    }

    fn page(&self) -> String {
        self.trial.read_with(self.cx, |trial, cx| {
            trial.grid().read(cx).shown_page(cx).snapshot()
        })
    }
}

#[gpui::test]
fn the_bytes_that_would_be_sent_are_shown_and_echoed_on_the_grid(cx: &mut TestAppContext) {
    let mut trial = Trial::open(cx);
    assert!(trial.page().starts_with("cursor 22,0\n"));
    let grid = trial
        .trial
        .read_with(trial.cx, |trial, _| trial.grid().clone());
    trial.confirm_in(grid.clone(), "你好");
    trial.cx.simulate_input("a");
    assert_eq!(trial.sent(), "a7 41 a6 6e 61");
    assert!(
        trial.page().contains("22 text    |你好a|"),
        "{}",
        trial.page()
    );

    trial.cx.simulate_keystrokes("up left");
    assert_eq!(trial.sent(), "a7 41 a6 6e 61 1b 5b 41 1b 5b 44");
    assert!(trial.page().starts_with("cursor 21,4\n"));

    trial.confirm_in(grid, "😀");
    assert_eq!(trial.sent(), "a7 41 a6 6e 61 1b 5b 41 1b 5b 44");
}

#[gpui::test]
fn only_the_latest_bytes_are_shown(cx: &mut TestAppContext) {
    let trial = Trial::open(cx);
    trial.cx.simulate_input(&"x".repeat(50));
    trial.cx.simulate_input("y");
    assert_eq!(trial.sent(), format!("… {}79", "78 ".repeat(23)));
}

#[gpui::test]
fn the_field_of_the_component_library_keeps_its_text_to_itself(cx: &mut TestAppContext) {
    let mut trial = Trial::open(cx);
    let field = trial.type_in_the_field();
    trial.confirm_in(field.clone(), "中文");
    trial.cx.simulate_input("a");
    let typed = field.read_with(trial.cx, |field, _| field.value());
    assert_eq!(typed.as_ref(), "中文a");
    assert_eq!(trial.sent(), "");
}

#[gpui::test]
fn clicking_twice_beside_a_dialog_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let mut trial = Trial::open(cx);
    trial.open_the_settings();
    trial.click_beside_the_dialog();
    trial.pass(WHILE_A_DIALOG_IS_STILL_LEAVING);
    trial.click_beside_the_dialog();
    trial.pass(LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE);

    trial.cx.simulate_input("a");
    assert_eq!(trial.sent(), "61");
}

#[gpui::test]
fn an_open_dialog_keeps_the_keyboard_when_what_had_it_is_gone(cx: &mut TestAppContext) {
    let mut trial = Trial::open(cx);
    trial.open_the_settings();
    trial.cx.update(|window, cx| window.blur(cx));
    trial.cx.run_until_parked();

    trial.cx.simulate_input("a");
    assert_eq!(trial.sent(), "");
}

#[gpui::test]
fn the_field_has_the_keyboard_again_after_a_dialog(cx: &mut TestAppContext) {
    let mut trial = Trial::open(cx);
    let field = trial.type_in_the_field();
    trial.open_the_settings();
    trial.click_beside_the_dialog();
    trial.pass(LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE);

    trial.cx.simulate_input("a");
    let typed = field.read_with(trial.cx, |field, _| field.value());
    assert_eq!(typed.as_ref(), "a");
    assert_eq!(trial.sent(), "");
}
