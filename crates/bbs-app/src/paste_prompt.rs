use std::rc::Rc;

use gpui::{
    App, FocusHandle, InteractiveElement, KeyBinding, NoAction, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use gpui_kit::component::{
    WindowExt,
    button::{Button, ButtonVariants},
    dialog::{DialogFooter, DialogId},
};

use crate::pasted_text::names_of;

pub const PROMPT: &str = "paste-prompt";
pub const PASTE_THE_REST_BUTTON: &str = "paste-the-rest";
pub const CANCEL_BUTTON: &str = "cancel-paste";
const KEY_CONTEXT: &str = "PastePrompt";
const TALLEST_LIST: f32 = 200.0;

pub(crate) fn ask_to_leave_out(
    without_code: &[char],
    focus_afterwards: FocusHandle,
    paste_the_rest: impl Fn(&mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> DialogId {
    cx.bind_keys([KeyBinding::new("enter", NoAction, Some(KEY_CONTEXT))]);
    let names = names_of(without_code);
    let paste_the_rest = Rc::new(paste_the_rest);
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let (shown, names) = (names.clone(), names.clone());
        let paste_the_rest = paste_the_rest.clone();
        let focus_afterwards = focus_afterwards.clone();
        dialog
            .title("有些字貼不上去")
            .description(
                "Big5-UAO 沒有下面這些字。要去掉它們，只貼其他的字嗎？在你決定之前什麼都不會送出。",
            )
            .child(
                div()
                    .id(PROMPT)
                    .debug_selector(|| PROMPT.to_owned())
                    .max_h(px(TALLEST_LIST))
                    .overflow_y_scroll()
                    .child(div().debug_selector(move || shown).child(names)),
            )
            .footer(
                div().key_context(KEY_CONTEXT).child(
                    DialogFooter::new()
                        .child(
                            Button::new(CANCEL_BUTTON)
                                .label("取消")
                                .debug_selector(|| CANCEL_BUTTON.to_owned())
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new(PASTE_THE_REST_BUTTON)
                                .primary()
                                .label("去掉這些字再貼上")
                                .debug_selector(|| PASTE_THE_REST_BUTTON.to_owned())
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    paste_the_rest(cx);
                                }),
                        ),
                ),
            )
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| window.focus(&focus_afterwards, cx))
    })
}
