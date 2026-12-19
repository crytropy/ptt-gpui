use std::rc::Rc;

use gpui::{App, InteractiveElement, ParentElement, Window, div};
use gpui_kit::component::{
    WindowExt,
    button::{Button, ButtonVariants},
    dialog::{DialogFooter, DialogId},
};

use crate::dialog_buttons::{KEY_CONTEXT, let_enter_press_the_focused_one};

pub const PROMPT: &str = "close-prompt";
pub const CLOSE_BUTTON: &str = "close-window";
pub const KEEP_OPEN_BUTTON: &str = "keep-window-open";

pub fn ask_to_close(
    on_answered: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> DialogId {
    let_enter_press_the_focused_one(cx);
    let on_answered = Rc::new(on_answered);
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let on_kept_open = on_answered.clone();
        let on_answered = on_answered.clone();
        dialog
            .title("關閉視窗？")
            .child(
                div()
                    .debug_selector(|| PROMPT.to_owned())
                    .child("關掉視窗會中斷連線。"),
            )
            .footer(
                div().key_context(KEY_CONTEXT).child(
                    DialogFooter::new()
                        .child(
                            Button::new(KEEP_OPEN_BUTTON)
                                .label("取消")
                                .debug_selector(|| KEEP_OPEN_BUTTON.to_owned())
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    on_kept_open(window, cx);
                                }),
                        )
                        .child(
                            Button::new(CLOSE_BUTTON)
                                .danger()
                                .label("關閉")
                                .debug_selector(|| CLOSE_BUTTON.to_owned())
                                .on_click(|_, window, _| window.remove_window()),
                        ),
                ),
            )
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| on_answered(window, cx))
    })
}
