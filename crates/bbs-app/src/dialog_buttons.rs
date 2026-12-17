use gpui::{App, KeyBinding, NoAction};

pub(crate) const KEY_CONTEXT: &str = "DialogButtons";

pub(crate) fn let_enter_press_the_focused_one(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("enter", NoAction, Some(KEY_CONTEXT))]);
}
