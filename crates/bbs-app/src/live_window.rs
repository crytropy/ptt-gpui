use gpui::{
    App, AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement, KeyBinding,
    ParentElement, Render, Styled, Window, div, prelude::FluentBuilder,
};
use gpui_kit::component::{
    Sizable, WindowExt,
    button::{Button, ButtonVariants},
    dialog::DialogId,
};

use crate::{
    grid_view::GridView,
    keys::TextToSend,
    paste_prompt::ask_to_leave_out,
    pasted_text::text_to_paste,
    session::{ConnectionStatus, Session},
    settings_page::settings_button,
    settings_store::SettingsStore,
    status_bar::status_bar,
};

pub const RECONNECT_BUTTON: &str = "reconnect";
pub const NOT_SENT_NOTICE: &str = "not-sent";
pub const PASTE_NOTICE: &str = "pasting";
pub const STOP_PASTING_BUTTON: &str = "stop-pasting";

gpui_kit::actions!(live_window, [Paste]);

pub struct LiveWindow {
    session: Entity<Session>,
    grid: Entity<GridView>,
    settings: Option<Entity<SettingsStore>>,
    paste_prompt: Option<DialogId>,
}

impl LiveWindow {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.bind_keys(["ctrl-shift-v", "shift-insert"].map(|key| KeyBinding::new(key, Paste, None)));
        cx.observe_in(&session, window, |this, _, window, cx| {
            this.close_the_paste_prompt_without_a_connection(window, cx);
            cx.notify();
        })
        .detach();
        let model = session.read(cx).model().clone();
        let grid = cx.new(|cx| {
            let session = session.clone();
            GridView::new(model, cx)
                .on_typed(move |bytes, cx| session.update(cx, |session, _| session.send(bytes)))
        });
        cx.observe(&grid, |_, _, cx| cx.notify()).detach();
        window.focus(&grid.focus_handle(cx), cx);
        Self {
            session,
            grid,
            settings: None,
            paste_prompt: None,
        }
    }

    pub fn with_settings(mut self, store: Entity<SettingsStore>) -> Self {
        self.settings = Some(store);
        self
    }

    pub fn grid(&self) -> &Entity<GridView> {
        &self.grid
    }

    pub fn reconnect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.grid.update(cx, |grid, cx| grid.start_over(window, cx));
        self.session.update(cx, |session, cx| session.reconnect(cx));
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if self.session.read(cx).status() != ConnectionStatus::Connected
            || self.grid.read(cx).is_composing()
        {
            return;
        }
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        let TextToSend {
            bytes,
            without_code,
        } = text_to_paste(&text);
        let session = self.session.clone();
        let paste = move |cx: &mut App| {
            session.update(cx, |session, cx| session.paste(&bytes, cx));
        };
        if without_code.is_empty() {
            paste(cx);
        } else {
            let grid = self.grid.focus_handle(cx);
            self.paste_prompt = Some(ask_to_leave_out(&without_code, grid, paste, window, cx));
        }
    }

    fn close_the_paste_prompt_without_a_connection(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.session.read(cx).status() != ConnectionStatus::Connected
            && let Some(prompt) = self.paste_prompt.take()
        {
            window.close_dialog_by_id(prompt, cx);
        }
    }

    fn status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let session = self.session.read(cx);
        let (status, is_pasting) = (session.status(), session.is_pasting());
        let notice = self.grid.read(cx).not_sent_notice();
        status_bar(status_text(status))
            .when_some(notice, |bar, notice| {
                bar.left(
                    div()
                        .debug_selector(|| NOT_SENT_NOTICE.to_owned())
                        .child(notice),
                )
            })
            .when(is_pasting, |bar| {
                bar.left(
                    div()
                        .debug_selector(|| PASTE_NOTICE.to_owned())
                        .child("貼上中…現在打的字貼完才送"),
                )
                .right(
                    Button::new(STOP_PASTING_BUTTON)
                        .small()
                        .label("停止貼上")
                        .debug_selector(|| STOP_PASTING_BUTTON.to_owned())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.session
                                .update(cx, |session, cx| session.stop_pasting(cx));
                        })),
                )
            })
            .when(status.can_reconnect(), |bar| {
                bar.right(
                    Button::new(RECONNECT_BUTTON)
                        .when(status.is_over(), |button| button.primary())
                        .small()
                        .label("重新連線")
                        .debug_selector(|| RECONNECT_BUTTON.to_owned())
                        .on_click(cx.listener(|this, _, window, cx| this.reconnect(window, cx))),
                )
            })
            .when_some(self.settings.as_ref(), |bar, store| {
                bar.right(settings_button(store))
            })
    }
}

impl Render for LiveWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .on_action(cx.listener(Self::paste))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.grid.clone()),
            )
            .child(self.status_bar(cx))
    }
}

fn status_text(status: ConnectionStatus) -> &'static str {
    match status {
        ConnectionStatus::Connecting => "連線中…",
        ConnectionStatus::Connected => "已連線",
        ConnectionStatus::Unreachable => "連不上站台",
        ConnectionStatus::Disconnected => "已斷線",
    }
}
