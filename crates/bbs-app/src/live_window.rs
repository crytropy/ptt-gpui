use std::rc::Rc;

use gpui::{
    App, AppContext, Context, Div, Entity, Focusable, InteractiveElement, IntoElement, KeyBinding,
    ParentElement, Render, SharedString, Styled, Window, div, prelude::FluentBuilder, px,
};
use gpui_kit::component::{
    Disableable, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    dialog::DialogId,
};

use crate::{
    close_prompt::ask_to_close,
    grid_view::GridView,
    keys::TextToSend,
    login::{
        AutomaticLogin, asks_for_the_account, asks_for_the_password, says_the_password_is_wrong,
    },
    lost_keyboard,
    passwords::{Password, Passwords, SavedPassword, StoreFailed},
    paste_prompt::ask_to_leave_out,
    pasted_text::text_to_paste,
    session::{ConnectionStatus, Session},
    settings_page::SettingsAccess,
    settings_store::{Problem, SettingsStore},
    site::Site,
    status_bar::status_bar,
};

pub const RECONNECT_BUTTON: &str = "reconnect";
pub const NOT_SENT_NOTICE: &str = "not-sent";
pub const PASTE_NOTICE: &str = "pasting";
pub const SEND_PASSWORD_BUTTON: &str = "send-password";
pub const PASSWORD_NOTICE: &str = "password-not-sent";
pub const LOGIN_NOTICE: &str = "login-refused";
pub const LOGIN_STAYS_ON_NOTICE: &str = "login-refused-but-not-saved";
pub const STOP_PASTING_BUTTON: &str = "stop-pasting";

const LONGEST_HOST: f32 = 240.0;

gpui_kit::actions!(live_window, [Paste]);

#[derive(Clone, Copy)]
enum RefusedLogin {
    TurnedOff,
    StillOnInTheFile,
}

pub struct LiveWindow {
    session: Entity<Session>,
    grid: Entity<GridView>,
    settings: Option<SettingsAccess>,
    last_status: ConnectionStatus,
    saved_password: SavedPassword,
    password_notice: Option<&'static str>,
    login: AutomaticLogin,
    refused_login: Option<RefusedLogin>,
    paste_prompt: Option<DialogId>,
    close_prompt: Option<DialogId>,
}

impl LiveWindow {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.bind_keys(["ctrl-shift-v", "shift-insert"].map(|key| KeyBinding::new(key, Paste, None)));
        cx.observe_in(&session, window, |this, _, window, cx| {
            this.follow_the_connection(window, cx);
        })
        .detach();
        let this = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            this.update(cx, |this, cx| this.may_close(window, cx))
                .unwrap_or(true)
        });
        let model = session.read(cx).model().clone();
        cx.observe(&model, |this, _, cx| this.follow_the_login(cx))
            .detach();
        let grid = cx.new(|cx| {
            let typed_to = session.clone();
            let asked = session.clone();
            GridView::new(model, cx)
                .on_typed(move |bytes, cx| typed_to.update(cx, |session, _| session.send(bytes)))
                .encoding_from(move |cx| asked.read(cx).site().encoding())
        });
        cx.observe(&grid, |this, _, cx| {
            this.follow_the_login(cx);
            cx.notify();
        })
        .detach();
        window.focus(&grid.focus_handle(cx), cx);
        lost_keyboard::goes_to_the_grid(&grid, window, cx);
        Self {
            last_status: session.read(cx).status(),
            session,
            grid,
            settings: None,
            saved_password: SavedPassword::Missing,
            password_notice: None,
            login: AutomaticLogin::Over,
            refused_login: None,
            paste_prompt: None,
            close_prompt: None,
        }
    }

    pub fn give_settings(
        &mut self,
        store: Entity<SettingsStore>,
        passwords: Entity<Passwords>,
        cx: &mut Context<Self>,
    ) {
        cx.observe(&passwords, |this, _, cx| this.look_for_the_password(cx))
            .detach();
        cx.observe(&store, |this, _, cx| this.correct_the_refusal_notice(cx))
            .detach();
        let this = cx.weak_entity();
        self.settings = Some(SettingsAccess {
            store,
            passwords,
            connect_to: Some(Rc::new(move |site, window, cx| {
                let _ = this.update(cx, |this, cx| this.connect_to(&site, window, cx));
            })),
        });
        self.look_for_the_password(cx);
    }

    pub fn log_in_once(&mut self, cx: &mut Context<Self>) {
        self.login = AutomaticLogin::WaitingForTheConnection {
            password_name: self.session.read(cx).site().password_name(),
        };
        self.follow_the_login(cx);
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
        self.refused_login = None;
        self.grid.update(cx, |grid, cx| grid.start_over(window, cx));
        self.session
            .update(cx, |session, cx| session.connect_to(site, cx));
        window.focus(&self.grid.focus_handle(cx), cx);
    }

    fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.session.read(cx).status().is_over() {
            return true;
        }
        if !window.is_window_active() {
            window.activate_window();
        }
        if self.close_prompt.is_none() {
            let this = cx.weak_entity();
            self.close_prompt = Some(ask_to_close(
                move |cx| {
                    let _ = this.update(cx, |this, _| this.close_prompt = None);
                },
                window,
                cx,
            ));
        }
        false
    }

    fn can_send(&self, cx: &App) -> bool {
        self.session.read(cx).status() == ConnectionStatus::Connected
            && !self.grid.read(cx).is_composing()
    }

    fn follow_the_connection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_the_paste_prompt_without_a_connection(window, cx);
        let status = self.session.read(cx).status();
        if self.last_status != status {
            self.last_status = status;
            self.look_for_the_password(cx);
        }
        self.follow_the_login(cx);
        cx.notify();
    }

    fn follow_the_login(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let is_connected = session.status() == ConnectionStatus::Connected;
        if let AutomaticLogin::WaitingForTheConnection { password_name } = &self.login {
            if *password_name != session.site().password_name() {
                self.login = AutomaticLogin::Over;
            } else if is_connected {
                self.login = match self.account_to_log_in_with(cx) {
                    Some(_) => AutomaticLogin::SendingTheAccount,
                    None => AutomaticLogin::Over,
                };
            } else {
                return;
            }
        }
        if !is_connected || session.person_has_sent() {
            self.login = AutomaticLogin::Over;
        }
        let page = session.model().read(cx);
        let is_composing = self.grid.read(cx).is_composing();
        match self.login {
            AutomaticLogin::SendingTheAccount | AutomaticLogin::SendingThePassword
                if is_composing =>
            {
                self.login = AutomaticLogin::Over;
            }
            AutomaticLogin::SendingTheAccount if asks_for_the_account(page) => {
                self.log_in_with_the_account(cx);
            }
            AutomaticLogin::SendingThePassword if asks_for_the_password(page) => {
                self.log_in_with_the_password(cx);
            }
            AutomaticLogin::WatchingForARefusal if says_the_password_is_wrong(page) => {
                self.turn_the_automatic_login_off(cx);
            }
            _ => {}
        }
    }

    fn account_to_log_in_with(&self, cx: &App) -> Option<String> {
        let settings = self.settings.as_ref()?;
        if self.saved_password != SavedPassword::Present {
            return None;
        }
        let name = self.session.read(cx).site().password_name();
        let site = settings.store.read(cx).settings().site_logging_in_at(&name);
        site.map(|site| site.account().to_owned())
    }

    fn log_in_with_the_account(&mut self, cx: &mut Context<Self>) {
        self.login = AutomaticLogin::Over;
        if let Some(account) = self.account_to_log_in_with(cx) {
            self.session
                .update(cx, |session, _| session.log_in_as(&account));
            self.login = AutomaticLogin::SendingThePassword;
        }
    }

    fn log_in_with_the_password(&mut self, cx: &mut Context<Self>) {
        self.login = AutomaticLogin::Over;
        if self.account_to_log_in_with(cx).is_some()
            && let Some(password) = self.read_the_password(cx)
        {
            self.session
                .update(cx, |session, cx| session.log_in_with(&password, cx));
            self.login = AutomaticLogin::WatchingForARefusal;
        }
        cx.notify();
    }

    fn turn_the_automatic_login_off(&mut self, cx: &mut Context<Self>) {
        self.login = AutomaticLogin::Over;
        let name = self.session.read(cx).site().password_name();
        if let Some(settings) = &self.settings {
            let problem = settings.store.update(cx, |store, cx| {
                store.change(|settings| settings.stop_logging_in_at(&name), cx);
                store.problem()
            });
            self.refused_login = Some(match problem {
                Some(Problem::NotSaved) => RefusedLogin::StillOnInTheFile,
                _ => RefusedLogin::TurnedOff,
            });
        }
        cx.notify();
    }

    fn correct_the_refusal_notice(&mut self, cx: &mut Context<Self>) {
        let (Some(settings), Some(RefusedLogin::StillOnInTheFile)) =
            (&self.settings, self.refused_login)
        else {
            return;
        };
        let store = settings.store.read(cx);
        let name = self.session.read(cx).site().password_name();
        if store.problem() != Some(Problem::NotSaved)
            && store.settings().site_logging_in_at(&name).is_none()
        {
            self.refused_login = Some(RefusedLogin::TurnedOff);
            cx.notify();
        }
    }

    fn look_for_the_password(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        self.saved_password = match &self.settings {
            Some(settings) if session.status() == ConnectionStatus::Connected => {
                settings.passwords.read(cx).look_for(session.site())
            }
            _ => SavedPassword::Missing,
        };
        self.password_notice =
            (self.saved_password == SavedPassword::Unreadable).then_some("讀不到存的密碼");
        cx.notify();
    }

    fn offers_the_password(&self, cx: &App) -> bool {
        self.saved_password != SavedPassword::Missing && !self.session.read(cx).password_was_sent()
    }

    fn send_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_send(cx) {
            return;
        }
        if let Some(password) = self.read_the_password(cx) {
            self.session
                .update(cx, |session, cx| session.send_password(&password, cx));
        }
        window.focus(&self.grid.focus_handle(cx), cx);
        cx.notify();
    }

    fn read_the_password(&mut self, cx: &App) -> Option<Password> {
        let passwords = self.settings.as_ref()?.passwords.read(cx);
        let password = passwords.read(self.session.read(cx).site());
        self.password_notice = match password {
            Ok(Some(_)) => None,
            Ok(None) => {
                self.saved_password = SavedPassword::Missing;
                Some("認證管理員裡已經沒有這個站台的密碼")
            }
            Err(StoreFailed) => Some("讀不到存的密碼，沒有送出"),
        };
        password.ok().flatten()
    }

    pub fn reconnect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.password_notice = None;
        self.refused_login = None;
        self.grid.update(cx, |grid, cx| grid.start_over(window, cx));
        self.session.update(cx, |session, cx| session.reconnect(cx));
        window.focus(&self.grid.focus_handle(cx), cx);
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_send(cx) {
            return;
        }
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        let TextToSend {
            bytes,
            without_code,
        } = text_to_paste(&text, self.session.read(cx).site().encoding());
        let session = self.session.clone();
        let paste = move |cx: &mut App| {
            session.update(cx, |session, cx| session.paste(&bytes, cx));
        };
        if without_code.is_empty() {
            paste(cx);
        } else {
            if !matches!(self.login, AutomaticLogin::WatchingForARefusal) {
                self.login = AutomaticLogin::Over;
            }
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
        let host = session.site().host().to_owned();
        status_bar(named(status_text(status)))
            .left(named(host).max_w(px(LONGEST_HOST)).truncate())
            .when(self.offers_the_password(cx), |bar| {
                bar.left(
                    Button::new(SEND_PASSWORD_BUTTON)
                        .small()
                        .label("送出密碼")
                        .disabled(is_pasting || is_composing)
                        .debug_selector(|| SEND_PASSWORD_BUTTON.to_owned())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.send_password(window, cx)),
                        ),
                )
            })
            .when_some(self.password_notice, |bar, notice| {
                bar.left(
                    div()
                        .debug_selector(|| PASSWORD_NOTICE.to_owned())
                        .child(notice),
                )
            })
            .when_some(self.refused_login, |bar, login| {
                let (selector, notice) = match login {
                    RefusedLogin::TurnedOff => (LOGIN_NOTICE, "密碼不對，已關掉這個站台的自動登入"),
                    RefusedLogin::StillOnInTheFile => (
                        LOGIN_STAYS_ON_NOTICE,
                        "密碼不對，但設定存不進檔案，下次開程式還會自動登入",
                    ),
                };
                bar.left(
                    div()
                        .debug_selector(move || selector.to_owned())
                        .child(notice),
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
                settings.add_buttons_to(bar)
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

fn named(text: impl Into<SharedString>) -> Div {
    let text = text.into();
    let name = text.clone();
    div().debug_selector(move || name.to_string()).child(text)
}

fn status_text(status: ConnectionStatus) -> &'static str {
    match status {
        ConnectionStatus::Connecting => "連線中…",
        ConnectionStatus::Connected => "已連線",
        ConnectionStatus::Unreachable => "連不上站台",
        ConnectionStatus::Disconnected => "已斷線",
    }
}
