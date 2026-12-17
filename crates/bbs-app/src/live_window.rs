use std::rc::Rc;

use gpui::{
    App, AppContext, ClickEvent, Context, Entity, Focusable, InteractiveElement, IntoElement,
    KeyBinding, ParentElement, Render, Styled, Window, div, prelude::FluentBuilder, px,
};
use gpui_kit::component::{
    Disableable, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    dialog::DialogId,
};

use crate::{
    grid_view::GridView,
    keys::TextToSend,
    passwords::Passwords,
    paste_prompt::ask_to_leave_out,
    pasted_text::text_to_paste,
    session::{ConnectionStatus, Session},
    settings_page::SettingsAccess,
    settings_store::SettingsStore,
    site::Site,
    status_bar::status_bar,
};

pub const RECONNECT_BUTTON: &str = "reconnect";
pub const NOT_SENT_NOTICE: &str = "not-sent";
pub const PASTE_NOTICE: &str = "pasting";
pub const SEND_PASSWORD_BUTTON: &str = "send-password";
pub const PASSWORD_NOTICE: &str = "password-not-sent";
pub const STOP_PASTING_BUTTON: &str = "stop-pasting";

const LONGEST_HOST: f32 = 240.0;

gpui_kit::actions!(live_window, [Paste]);

pub struct LiveWindow {
    session: Entity<Session>,
    grid: Entity<GridView>,
    settings: Option<SettingsAccess>,
    password_notice: Option<&'static str>,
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
            password_notice: None,
            paste_prompt: None,
        }
    }

    pub fn give_settings(
        &mut self,
        store: Entity<SettingsStore>,
        passwords: Entity<Passwords>,
        cx: &mut Context<Self>,
    ) {
        cx.observe(&passwords, |_, _, cx| cx.notify()).detach();
        let this = cx.weak_entity();
        self.settings = Some(SettingsAccess {
            store,
            passwords,
            connect_to: Some(Rc::new(move |site, window, cx| {
                let _ = this.update(cx, |this, cx| this.connect_to(&site, window, cx));
            })),
        });
    }

    pub fn grid(&self) -> &Entity<GridView> {
        &self.grid
    }

    pub fn connect_to(&mut self, site: &Site, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(SettingsAccess { store, .. }) = &self.settings {
            store.update(cx, |store, cx| {
                store.change(|settings| settings.connect_first_to(site), cx);
            });
        }
        window.close_all_dialogs(cx);
        self.password_notice = None;
        self.grid.update(cx, |grid, cx| grid.start_over(window, cx));
        self.session
            .update(cx, |session, cx| session.connect_to(site, cx));
        window.focus(&self.grid.focus_handle(cx), cx);
    }

    fn offers_the_password(&self, cx: &App) -> bool {
        let session = self.session.read(cx);
        session.status() == ConnectionStatus::Connected
            && session
                .site()
                .zip(self.settings.as_ref())
                .is_some_and(|(site, settings)| settings.passwords.read(cx).is_saved(site))
    }

    fn send_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        if session.status() != ConnectionStatus::Connected
            || session.is_pasting()
            || self.grid.read(cx).is_composing()
        {
            return;
        }
        let Some((site, settings)) = session.site().zip(self.settings.as_ref()) else {
            return;
        };
        self.password_notice = match settings.passwords.read(cx).read(site) {
            Ok(Some(password)) => {
                self.session.update(cx, |session, _| {
                    session.send(password.reveal().as_bytes().to_vec());
                });
                None
            }
            Ok(None) => Some("認證管理員裡已經沒有這個站台的密碼"),
            Err(_) => Some("讀不到存的密碼，沒有送出"),
        };
        window.focus(&self.grid.focus_handle(cx), cx);
        cx.notify();
    }

    pub fn reconnect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.password_notice = None;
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
        let grid = self.grid.read(cx);
        let (notice, is_composing) = (grid.not_sent_notice(), grid.is_composing());
        let host = session.site().map(|site| site.host().to_owned());
        status_bar(status_text(status))
            .when_some(host, |bar, host| {
                bar.left(div().max_w(px(LONGEST_HOST)).truncate().child(host))
            })
            .when_some(self.password_notice, |bar, notice| {
                bar.left(
                    div()
                        .debug_selector(|| PASSWORD_NOTICE.to_owned())
                        .child(notice),
                )
            })
            .when(self.offers_the_password(cx), |bar| {
                bar.right(
                    Button::new(SEND_PASSWORD_BUTTON)
                        .small()
                        .label("送出密碼")
                        .disabled(is_pasting || is_composing)
                        .debug_selector(|| SEND_PASSWORD_BUTTON.to_owned())
                        .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                            if event.click_count() < 2 {
                                this.send_password(window, cx);
                            }
                        })),
                )
            })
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
            .when_some(self.settings.as_ref(), |bar, settings| {
                bar.right(settings.sites_button())
                    .right(settings.settings_button())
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
