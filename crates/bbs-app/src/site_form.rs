use gpui::{
    App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Subscription, Window, div, prelude::FluentBuilder, px,
};
use gpui_kit::component::{
    Disableable, Sizable, WindowExt,
    alert::Alert,
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    dialog::DialogFooter,
    form::{field, v_form},
    input::{Input, InputEvent, InputState},
    radio::{Radio, RadioGroup},
};

use crate::{
    bundled_font,
    dialog_buttons::{KEY_CONTEXT, let_enter_press_the_focused_one},
    passwords::{Password, PasswordError, Passwords, SavedPassword},
    settings_store::SettingsStore,
    site::{ConnectionKind, Encoding, LoginError, SCHEME, Site, without_a_scheme_before_another},
    site_changes::{PasswordChoice, SiteChangeError, put_site},
};

pub const ADDRESS_FIELD: &str = "site-address";
pub const PASSWORD_FIELD: &str = "site-password";
pub const SAVE_PASSWORD_BOX: &str = "save-password";
pub const ACCOUNT_FIELD: &str = "bbs-account";
pub const AUTO_LOGIN_BOX: &str = "auto-login";
pub const FORM_ERROR: &str = "site-form-error";
pub const SAVE_BUTTON: &str = "save-site";
pub const CANCEL_BUTTON: &str = "cancel-site";

const UNREADABLE_PASSWORD: &str =
    "讀不到存的密碼。要換就重新輸入；要刪掉就取消「存密碼」，再按「儲存」";
const WIDTH: f32 = 560.0;
const SHORTEST: f32 = 120.0;
const SPACE_AROUND: f32 = 220.0;

pub struct SiteForm {
    store: Entity<SettingsStore>,
    passwords: Entity<Passwords>,
    replacing: Option<Site>,
    connection: ConnectionKind,
    encoding: Encoding,
    address: Entity<InputState>,
    saves_password: bool,
    password: Entity<InputState>,
    account: Entity<InputState>,
    logs_in: bool,
    error: Option<&'static str>,
    _subscriptions: [Subscription; 3],
}

pub fn open(
    replacing: Option<Site>,
    store: &Entity<SettingsStore>,
    passwords: &Entity<Passwords>,
    window: &mut Window,
    cx: &mut App,
) {
    let_enter_press_the_focused_one(cx);
    let title = if replacing.is_some() {
        "編輯站台"
    } else {
        "新增站台"
    };
    let form = cx.new(|cx| SiteForm::new(replacing, store.clone(), passwords.clone(), window, cx));
    let address = form.read(cx).address.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let saving = form.clone();
        dialog
            .title(title)
            .w(px(WIDTH))
            .font_family(bundled_font::FAMILY)
            .on_ok(|_, _, _| false)
            .child(form.clone())
            .footer(
                div().key_context(KEY_CONTEXT).child(
                    DialogFooter::new()
                        .child(
                            Button::new(CANCEL_BUTTON)
                                .label("取消")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(Button::new(SAVE_BUTTON).primary().label("儲存").on_click(
                            move |_, window, cx| {
                                saving.update(cx, |form, cx| form.save(window, cx));
                            },
                        )),
                ),
            )
    });
    address.update(cx, |address, cx| address.focus(window, cx));
}

fn filled_in_with(text: &str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    cx.new(|cx| {
        let mut input = InputState::new(window, cx);
        input.set_value(text.to_owned(), window, cx);
        input
    })
}

impl SiteForm {
    fn new(
        replacing: Option<Site>,
        store: Entity<SettingsStore>,
        passwords: Entity<Passwords>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let shown = replacing.as_ref().map_or(SCHEME, Site::address);
        let address = filled_in_with(shown, window, cx);
        let saved = replacing.as_ref().map_or(SavedPassword::Missing, |site| {
            passwords.read(cx).look_for(site)
        });
        let (hint, error) = match saved {
            SavedPassword::Missing => ("密碼", None),
            SavedPassword::Present => ("已經存了，要換才填", None),
            SavedPassword::Unreadable => ("密碼", Some(UNREADABLE_PASSWORD)),
        };
        let password = cx.new(|cx| InputState::new(window, cx).masked(true).placeholder(hint));
        let typed_account = replacing.as_ref().map_or("", Site::account);
        let account = filled_in_with(typed_account, window, cx);
        let subscriptions = [&address, &password, &account].map(|input| {
            cx.subscribe_in(input, window, |this, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => this.save(window, cx),
                InputEvent::Change => this.show_error(None, cx),
                InputEvent::Blur | InputEvent::Focus => {}
            })
        });
        Self {
            store,
            passwords,
            connection: replacing.as_ref().map(Site::connection).unwrap_or_default(),
            encoding: replacing.as_ref().map(Site::encoding).unwrap_or_default(),
            logs_in: replacing.as_ref().is_some_and(Site::logs_in),
            replacing,
            address,
            account,
            saves_password: saved != SavedPassword::Missing,
            password,
            error,
            _subscriptions: subscriptions,
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.try_to_save(cx) {
            Ok(()) => window.close_dialog(cx),
            Err(error) => self.show_error(Some(error), cx),
        }
    }

    fn try_to_save(&self, cx: &mut App) -> Result<(), &'static str> {
        let address = self.address.read(cx).value();
        let address = without_a_scheme_before_another(&address);
        let site =
            Site::new(self.connection, self.encoding, address).map_err(|error| error.message())?;
        let site = site
            .with_login(&self.account.read(cx).value(), self.logs_in)
            .map_err(LoginError::message)?;
        let settings = self.store.read(cx).settings();
        let old = self
            .replacing
            .as_ref()
            .and_then(|old| settings.listed_as(old));
        let is_listed = settings
            .listed_sites()
            .iter()
            .filter(|listed| {
                !old.as_ref()
                    .is_some_and(|old| listed.is_the_same_connection_as(old))
            })
            .any(|listed| listed.password_name() == site.password_name());
        if is_listed {
            return Err("清單裡已經有這個位址的站台");
        }
        if self.logs_in && !self.saves_password {
            return Err("要自動登入就要勾「存密碼」");
        }
        let choice = self.password_choice(&site, cx)?;
        put_site(
            self.replacing.as_ref(),
            site,
            choice,
            &self.store,
            &self.passwords,
            cx,
        )
        .map_err(|error| match error {
            SiteChangeError::PasswordNotSaved => {
                "Windows 認證管理員存不進這個密碼，站台沒有改。可以不存密碼再試一次"
            }
            SiteChangeError::PasswordNotDeleted => "Windows 認證管理員刪不掉原本的密碼，站台沒有改",
        })
    }

    fn password_choice(&self, site: &Site, cx: &App) -> Result<PasswordChoice, &'static str> {
        if !self.saves_password {
            return Ok(PasswordChoice::DoNotSave);
        }
        let saved_for = self
            .replacing
            .as_ref()
            .filter(|site| self.passwords.read(cx).look_for(site) != SavedPassword::Missing);
        match Password::new(&self.password.read(cx).value()) {
            Ok(password) => Ok(PasswordChoice::Save(password)),
            Err(PasswordError::NotTypeable) => Err("密碼只能用半形的英文字母、數字和符號"),
            Err(PasswordError::Empty) => match saved_for {
                Some(old) if old.password_name() == site.password_name() => {
                    Ok(PasswordChoice::LeaveAsItIs)
                }
                Some(_) => Err("位址改了，原本存的密碼不會送到新的位址。請重新輸入密碼，或不要存"),
                None => Err("請輸入要存的密碼，或不要存"),
            },
        }
    }

    fn show_error(&mut self, error: Option<&'static str>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }
}

impl Render for SiteForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tallest = (f32::from(window.viewport_size().height) - SPACE_AROUND).max(SHORTEST);
        let can_save_passwords = self.passwords.read(cx).can_be_saved();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().id("site-form").max_h(px(tallest)).overflow_y_scroll().child(v_form()
                    .child(
                        field().label("位址").child(
                            Input::new(&self.address)
                                .id(ADDRESS_FIELD)
                                .aria_label("位址"),
                        ),
                    )
                    .child(
                        field().label("連線方式").child(
                            RadioGroup::horizontal("connection-kind")
                                .children(ConnectionKind::ALL.map(|kind| {
                                    Radio::new(kind.name()).label(kind.name())
                                }))
                                .selected_index(
                                    ConnectionKind::ALL
                                        .iter()
                                        .position(|kind| *kind == self.connection),
                                )
                                .on_change(cx.listener(|this, index: &usize, _, cx| {
                                    this.connection = ConnectionKind::ALL[*index];
                                    this.show_error(None, cx);
                                })),
                        ),
                    )
                    .child(
                        field().label("編碼").child(
                            RadioGroup::horizontal("encoding")
                                .children(Encoding::ALL.map(|encoding| {
                                    Radio::new(encoding.name()).label(encoding.name())
                                }))
                                .selected_index(
                                    Encoding::ALL
                                        .iter()
                                        .position(|encoding| *encoding == self.encoding),
                                )
                                .on_change(cx.listener(|this, index: &usize, _, cx| {
                                    this.encoding = Encoding::ALL[*index];
                                    this.show_error(None, cx);
                                })),
                        ),
                    )
                    .child(
                        field()
                            .label("BBS 帳號")
                            .description("在登入頁打的代號，不是 SSH 位址裡的 bbsu。不自動登入可以不填")
                            .child(
                                Input::new(&self.account)
                                    .id(ACCOUNT_FIELD)
                                    .aria_label("BBS 帳號"),
                            ),
                    )
                    .child(
                        field()
                            .label("密碼")
                            .description(if can_save_passwords {
                                "存在 Windows 認證管理員，不在設定檔裡。不自動登入時，要自己按「送出密碼」才會送"
                            } else {
                                "這台電腦沒有 Windows 認證管理員，不能存密碼"
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        Checkbox::new(SAVE_PASSWORD_BOX)
                                            .label("存密碼")
                                            .checked(self.saves_password)
                                            .disabled(!can_save_passwords)
                                            .on_change(cx.listener(|this, saves: &bool, _, cx| {
                                                this.saves_password = *saves;
                                                this.show_error(None, cx);
                                            })),
                                    )
                                    .when(self.saves_password, |fields| {
                                        fields.child(
                                            Input::new(&self.password)
                                                .id(PASSWORD_FIELD)
                                                .aria_label("密碼"),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        field()
                            .label("登入")
                            .description("開程式後第一次連上時，自動送出帳號和密碼")
                            .child(
                                Checkbox::new(AUTO_LOGIN_BOX)
                                    .label("自動登入")
                                    .checked(self.logs_in)
                                    .on_change(cx.listener(|this, logs_in: &bool, _, cx| {
                                        this.logs_in = *logs_in;
                                        this.show_error(None, cx);
                                    })),
                            ),
                    ),
                ),
            )
            .when_some(self.error, |form, error| {
                form.child(
                    div()
                        .debug_selector(|| FORM_ERROR.to_owned())
                        .child(Alert::error("site-form-alert", error).small()),
                )
            })
    }
}
